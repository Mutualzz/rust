use std::io::Cursor;
use std::sync::Arc;
use std::time::Duration;

use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Source};

pub struct LoadedAudio {
    pub source_url: String,
    bytes: Arc<[u8]>,
}

impl LoadedAudio {
    pub fn new(source_url: String, bytes: Vec<u8>) -> Self {
        Self {
            source_url,
            bytes: Arc::from(bytes),
        }
    }
}

#[derive(Default)]
pub struct ProfileMusicAudio {
    output: Option<MixerDeviceSink>,
    player: Option<Player>,
    loaded: Option<LoadedAudio>,
}

impl ProfileMusicAudio {
    pub fn loaded_url(&self) -> Option<&str> {
        self.loaded
            .as_ref()
            .map(|loaded| loaded.source_url.as_str())
    }

    pub fn set_loaded(&mut self, loaded: LoadedAudio) {
        self.stop();
        self.loaded = Some(loaded);
    }

    pub fn has_live_player(&self) -> bool {
        self.player.as_ref().is_some_and(|player| !player.empty())
    }

    pub fn start(&mut self, from_seconds: f64, gain: f32) -> anyhow::Result<Option<f64>> {
        let loaded = self
            .loaded
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("no audio loaded"))?;
        if self.output.is_none() {
            let mut output = DeviceSinkBuilder::open_default_sink()?;
            output.log_on_drop(false);
            self.output = Some(output);
        }
        let output = self
            .output
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("no audio output"))?;
        let byte_len = loaded.bytes.len() as u64;
        let decoder = Decoder::builder()
            .with_data(Cursor::new(loaded.bytes.clone()))
            .with_byte_len(byte_len)
            .with_seekable(true)
            .build()?;
        let duration = decoder
            .total_duration()
            .map(|duration| duration.as_secs_f64());
        if let Some(previous) = self.player.take() {
            previous.stop();
        }
        let player = Player::connect_new(output.mixer());
        player.set_volume(gain);
        player.append(decoder);
        if from_seconds > 0.0 {
            let _ = player.try_seek(Duration::from_secs_f64(from_seconds));
        }
        player.play();
        self.player = Some(player);
        Ok(duration)
    }

    pub fn resume(&self) {
        if let Some(player) = &self.player {
            player.play();
        }
    }

    pub fn pause(&self) {
        if let Some(player) = &self.player {
            player.pause();
        }
    }

    pub fn seek(&self, seconds: f64) -> bool {
        self.player.as_ref().is_some_and(|player| {
            !player.empty()
                && player
                    .try_seek(Duration::from_secs_f64(seconds.max(0.0)))
                    .is_ok()
        })
    }

    pub fn position(&self) -> Option<f64> {
        self.player
            .as_ref()
            .map(|player| player.get_pos().as_secs_f64())
    }

    pub fn set_gain(&self, gain: f32) {
        if let Some(player) = &self.player {
            player.set_volume(gain);
        }
    }

    pub fn stop(&mut self) {
        if let Some(player) = self.player.take() {
            player.stop();
        }
    }
}

impl Drop for ProfileMusicAudio {
    fn drop(&mut self) {
        self.stop();
    }
}
