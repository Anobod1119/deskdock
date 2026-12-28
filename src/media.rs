//! Now-playing bridge built on Windows SMTC (System Media Transport Controls).
//! Polls the current media session on a worker thread and forwards state to the
//! GPUI thread; play/pause/next/prev commands are executed on the same thread.

use std::time::Duration;

use async_channel::{Receiver, Sender};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};

use crate::state::{BgEvent, MediaCmd, MediaInfo};

pub fn spawn_media_thread(tx: Sender<BgEvent>, cmd_rx: Receiver<MediaCmd>) {
    std::thread::Builder::new()
        .name("deskdock-media".into())
        .spawn(move || {
            unsafe {
                let _ = RoInitialize(RO_INIT_MULTITHREADED);
            }
            let mut manager: Option<GlobalSystemMediaTransportControlsSessionManager> = None;
            let mut last = MediaInfo::default();
            let mut idle_ticks = 0u32;

            loop {
                // Run any pending transport commands.
                while let Ok(cmd) = cmd_rx.try_recv() {
                    if manager.is_none() {
                        manager = request_manager();
                    }
                    if let Some(m) = &manager
                        && let Ok(session) = m.GetCurrentSession()
                    {
                        let op = match cmd {
                            MediaCmd::PlayPause => session.TryTogglePlayPauseAsync(),
                            MediaCmd::Next => session.TrySkipNextAsync(),
                            MediaCmd::Prev => session.TrySkipPreviousAsync(),
                        };
                        if let Ok(op) = op {
                            let _ = op.join();
                        }
                    }
                }

                if manager.is_none() {
                    manager = request_manager();
                }

                let mut info = MediaInfo::default();
                if let Some(m) = &manager
                    && let Ok(session) = m.GetCurrentSession()
                    && let Some(Ok(props)) = session
                        .TryGetMediaPropertiesAsync()
                        .ok()
                        .map(|op| op.join())
                {
                    let title = props.Title().map(|h| h.to_string()).unwrap_or_default();
                    let artist = props.Artist().map(|h| h.to_string()).unwrap_or_default();
                    let playing = session
                        .GetPlaybackInfo()
                        .ok()
                        .and_then(|p| p.PlaybackStatus().ok())
                        .map(|s| {
                            s == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing
                        })
                        .unwrap_or(false);
                    let app = session
                        .SourceAppUserModelId()
                        .map(|h| friendly_media_app(&h.to_string()))
                        .unwrap_or_default();
                    info = MediaInfo {
                        has_session: !title.is_empty(),
                        title,
                        artist,
                        playing,
                        app,
                    };
                }

                let changed = info.title != last.title
                    || info.artist != last.artist
                    || info.playing != last.playing
                    || info.has_session != last.has_session
                    || info.app != last.app;
                if changed {
                    last = info.clone();
                    if tx.send_blocking(BgEvent::Media(info)).is_err() {
                        break;
                    }
                }

                // If no session is found for a while, drop and re-request the manager
                // (it can go stale after sleep/resume).
                if last.has_session {
                    idle_ticks = 0;
                } else {
                    idle_ticks += 1;
                    if idle_ticks >= 12 {
                        manager = None;
                        idle_ticks = 0;
                    }
                }
                std::thread::sleep(Duration::from_millis(1200));
            }
        })
        .ok();
}

fn request_manager() -> Option<GlobalSystemMediaTransportControlsSessionManager> {
    GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .ok()
        .and_then(|op| op.join().ok())
}

fn friendly_media_app(aumid: &str) -> String {
    let lower = aumid.to_lowercase();
    if lower.contains("spotify") {
        "Spotify".into()
    } else if lower.contains("zunemusic") || lower.contains("mediaplayer") {
        "媒体播放器".into()
    } else if lower.contains("chrome") {
        "Chrome".into()
    } else if lower.contains("msedge") {
        "Edge".into()
    } else if lower.contains("firefox") || lower.starts_with("308046b0af4a39cb") {
        "Firefox".into()
    } else if lower.contains("cloudmusic") || lower.contains("netease") {
        "网易云音乐".into()
    } else if lower.contains("bilibili") {
        "哔哩哔哩".into()
    } else if lower.contains("douyin") || lower.contains("aweme") {
        "抖音".into()
    } else if lower.contains("qqmusic") {
        "QQ音乐".into()
    } else if lower.contains("kugou") {
        "酷狗音乐".into()
    } else if lower.contains("foobar") {
        "foobar2000".into()
    } else if lower.contains("vlc") {
        "VLC".into()
    } else if lower.contains("potplayer") {
        "PotPlayer".into()
    } else if lower.contains("musicbee") {
        "MusicBee".into()
    } else if lower.contains("applemusic") || lower.contains("appleinc.apple") {
        "Apple Music".into()
    } else if lower.is_empty() {
        String::new()
    } else {
        // Fall back to the executable-ish tail of the AUMID.
        lower
            .split(['!', '\\'])
            .next_back()
            .unwrap_or("")
            .trim_end_matches(".exe")
            .to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::friendly_media_app;

    #[test]
    fn maps_common_media_app_ids() {
        assert_eq!(friendly_media_app("Spotify.exe"), "Spotify");
        assert_eq!(
            friendly_media_app("com.bilibili.bilibilicomputer!App"),
            "哔哩哔哩"
        );
        assert_eq!(
            friendly_media_app("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"),
            "媒体播放器"
        );
        assert_eq!(friendly_media_app("308046B0AF4A39CB"), "Firefox");
        assert_eq!(friendly_media_app(""), "");
    }
}
