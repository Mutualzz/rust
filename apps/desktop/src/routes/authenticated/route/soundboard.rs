use super::*;

use std::sync::Arc;

use gpui_tokio::Tokio;
use mutualzz_client::voice::VoiceConnectionStatus;
use mutualzz_protocol::{Expression, VoiceChannelEffectSendPayload};

use crate::components::call::stage::soundboard_picker::SoundboardPickerData;
use crate::stores::sound_store::{self, SoundboardClip};
use crate::stores::voice_store::VoiceStore;

const SOUNDBOARD_MAX_BYTES: usize = 4 * 1024 * 1024;
const SOUNDBOARD_CACHE_LIMIT: usize = 64;

#[derive(Default)]
pub(crate) struct SoundboardCache {
    bytes_by_url: HashMap<String, Arc<[u8]>>,
}

impl gpui::Global for SoundboardCache {}

pub fn with_sound_bytes(
    url: String,
    cx: &mut App,
    on_ready: impl FnOnce(Arc<[u8]>, &mut App) + 'static,
) {
    let cached = cx
        .try_global::<SoundboardCache>()
        .and_then(|cache| cache.bytes_by_url.get(&url).cloned());
    if let Some(bytes) = cached {
        cx.defer(move |cx| on_ready(bytes, cx));
        return;
    }
    let download_url = url.clone();
    let download = Tokio::spawn(cx, async move {
        mutualzz_client::download::download_public(&download_url, SOUNDBOARD_MAX_BYTES).await
    });
    cx.spawn(async move |cx| {
        let bytes: Arc<[u8]> = match download.await {
            Ok(Ok(bytes)) => bytes.into(),
            Ok(Err(error)) => {
                eprintln!("soundboard sound failed to download: {error:#}");
                return;
            }
            Err(error) => {
                eprintln!("soundboard sound failed to download: {error:#}");
                return;
            }
        };
        cx.update(|cx| {
            let cache = cx.default_global::<SoundboardCache>();
            if cache.bytes_by_url.len() >= SOUNDBOARD_CACHE_LIMIT {
                cache.bytes_by_url.clear();
            }
            cache.bytes_by_url.insert(url, bytes.clone());
            on_ready(bytes, cx);
        });
    })
    .detach();
}

pub fn merge_soundboard_sounds(sounds: Vec<Expression>, cx: &mut App) {
    let Some(chat) = super::space_menu::opener_chat(cx) else {
        return;
    };
    let state = chat.read(cx).state.clone();
    state.update(cx, |state, cx| {
        state.merge_soundboard_sounds(sounds);
        cx.notify();
    });
}

impl ChatView {
    pub(crate) fn soundboard_picker_data(
        &self,
        state: &ClientState,
        chat: gpui::WeakEntity<Self>,
    ) -> SoundboardPickerData {
        let voice = &state.voice;
        let channel_id = voice.current_channel_id().map(str::to_owned);
        let space_id = channel_id
            .as_deref()
            .and_then(|channel_id| state.channels.get(channel_id))
            .and_then(|channel| channel.space_id.clone());
        SoundboardPickerData {
            state: self.state.clone(),
            rest: self.rest.clone(),
            chat,
            channel_id,
            space_id,
            deafened: voice.effective_self_deaf(),
            space_muted: voice.space_mute,
        }
    }

    pub(crate) fn play_soundboard_effect(
        &mut self,
        payload: VoiceChannelEffectSendPayload,
        cx: &mut Context<Self>,
    ) {
        let settings = cx.global::<VoiceStore>().soundboard.clone();
        if !settings.should_play(&payload.user_id) {
            return;
        }
        let url = self
            .rest
            .sound_url(&payload.sound.id, &payload.sound.asset_hash);
        let device_id = Self::resolved_devices(cx).1;
        let channel_id = payload.channel_id.clone();
        let sender_id = payload.user_id.clone();
        let clip = move |bytes: Arc<[u8]>| SoundboardClip {
            sender_id: payload.user_id.clone(),
            bytes,
            sound_volume: payload.sound.clamped_volume(),
            volume_factor: settings.volume_factor(),
            device_id: device_id.clone(),
        };
        let chat = cx.weak_entity();
        with_sound_bytes(url, cx, move |bytes, cx| {
            let Some(chat) = chat.upgrade() else {
                return;
            };
            let voice = &chat.read(cx).state.read(cx).voice;
            let still_listening = voice.status == VoiceConnectionStatus::Connected
                && voice.current_channel_id() == Some(channel_id.as_str())
                && !voice.effective_self_deaf()
                && cx.global::<VoiceStore>().soundboard.should_play(&sender_id);
            if still_listening {
                sound_store::play_soundboard(clip(bytes), cx);
            }
        });
    }

    pub(crate) fn set_soundboard_volume(
        &mut self,
        volume: f32,
        persist: bool,
        cx: &mut Context<Self>,
    ) {
        let volume_factor = cx.update_global::<VoiceStore, _>(|store, _cx| {
            store.soundboard.set_volume(volume);
            if persist {
                store.save();
            }
            store.soundboard.volume_factor()
        });
        sound_store::set_soundboard_volume(volume_factor, cx);
        cx.notify();
    }

    pub(crate) fn toggle_user_soundboard_muted(&mut self, user_id: &str, cx: &mut Context<Self>) {
        let muted = cx.update_global::<VoiceStore, _>(|store, _cx| {
            let muted = store.soundboard.toggle_user_muted(user_id);
            store.save();
            muted
        });
        if muted {
            sound_store::stop_soundboard_from(user_id.to_owned(), cx);
        }
        cx.notify();
    }

    pub(crate) fn record_soundboard_play(&mut self, sound_id: &str, cx: &mut Context<Self>) {
        cx.update_global::<VoiceStore, _>(|store, _cx| {
            store.soundboard.record_play(sound_id);
            store.save();
        });
    }
}
