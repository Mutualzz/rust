use gpui::{AsyncApp, Context, PathPromptOptions, WeakEntity};
use gpui_tokio::Tokio;
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::{ProfileBlockContent, ProfileGalleryImage};

use crate::components::profile::editor::profile_editor_page::ProfileEditorState;
use crate::components::profile::editor::utils::profile_editor::api_error_message;

pub const PROFILE_GALLERY_MAX_IMAGES: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockAsset {
    Image,
    Music,
    GalleryImage,
    Banner,
    Background,
    ProfileMusic,
}

impl BlockAsset {
    fn asset_type(self) -> &'static str {
        match self {
            Self::Image | Self::GalleryImage => "image",
            Self::Music | Self::ProfileMusic => "music",
            Self::Banner => "banner",
            Self::Background => "background",
        }
    }

    fn label(self) -> String {
        let key = match self {
            Self::Image | Self::GalleryImage => "settings:profile.inspector.assetLabels.image",
            Self::Music => "settings:profile.inspector.assetLabels.music",
            Self::Banner => "settings:profile.inspector.assetLabels.banner",
            Self::Background => "settings:profile.inspector.assetLabels.background",
            Self::ProfileMusic => "settings:profile.inspector.assetLabels.profileMusic",
        };
        t(key)
    }

    fn targets_draft(self) -> bool {
        matches!(self, Self::Banner | Self::Background | Self::ProfileMusic)
    }
}

pub fn append_gallery_image(content: &mut ProfileBlockContent, src: String) {
    if let ProfileBlockContent::Gallery { images, .. } = content
        && images.len() < PROFILE_GALLERY_MAX_IMAGES
    {
        images.push(ProfileGalleryImage { src });
    }
}

fn apply_uploaded_page_asset(
    draft: &mut crate::components::profile::editor::utils::profile_editor::ProfileDraft,
    asset: BlockAsset,
    hash: &str,
) {
    match asset {
        BlockAsset::Banner => draft.banner = Some(hash.to_owned()),
        BlockAsset::Background => draft.background_image = Some(hash.to_owned()),
        BlockAsset::ProfileMusic => {
            draft.profile_music_url = Some(hash.to_owned());
            draft.profile_music_track_id = None;
            draft.profile_music_track_selection = None;
        }
        _ => {}
    }
}

fn apply_uploaded_asset(content: &mut ProfileBlockContent, asset: BlockAsset, hash: &str) {
    match (asset, content) {
        (BlockAsset::Image, content @ ProfileBlockContent::Image { .. }) => {
            crate::components::profile::editor::profile_image_crop_inspector::set_image_src(
                content,
                hash.to_owned(),
            );
        }
        (
            BlockAsset::Music,
            ProfileBlockContent::Music {
                audio_hash,
                youtube_url,
                track,
                spotify_url,
                ..
            },
        ) => {
            *audio_hash = Some(hash.to_owned());
            *youtube_url = None;
            *track = None;
            *spotify_url = None;
        }
        (BlockAsset::GalleryImage, content) => append_gallery_image(content, hash.to_owned()),
        _ => {}
    }
}

async fn upload_one(
    state: &WeakEntity<ProfileEditorState>,
    asset: BlockAsset,
    block_id: &str,
    path: std::path::PathBuf,
    cx: &mut AsyncApp,
) {
    let Ok(request) = state.update(cx, |state, cx| {
        state.uploading_block_asset = Some(asset);
        cx.notify();
        let rest = state.rest().clone();
        Tokio::spawn_result(cx, async move {
            rest.upload_profile_asset_path(path, asset.asset_type())
                .await
        })
    }) else {
        return;
    };
    let result = request.await;
    let block_id = block_id.to_owned();
    let _ = state.update(cx, |state, cx| {
        state.uploading_block_asset = None;
        let label = asset.label();
        match result {
            Ok(hash) if asset.targets_draft() => {
                state.update_draft(cx, |draft| apply_uploaded_page_asset(draft, asset, &hash));
                crate::components::toast::show_success(
                    t_args(
                        "settings:profile.inspector.assetUploaded",
                        &[("label", &label)],
                    ),
                    cx,
                );
            }
            Ok(hash) => {
                state.set_blocks(cx, |blocks| {
                    blocks
                        .iter()
                        .cloned()
                        .map(|mut block| {
                            if block.id == block_id {
                                apply_uploaded_asset(&mut block.content, asset, &hash);
                            }
                            block
                        })
                        .collect()
                });
                crate::components::toast::show_success(
                    t_args(
                        "settings:profile.inspector.assetUploaded",
                        &[("label", &label)],
                    ),
                    cx,
                );
            }
            Err(error) => {
                crate::components::toast::show_error(
                    api_error_message(
                        &error,
                        &t_args(
                            "settings:profile.inspector.failedUploadAsset",
                            &[("label", &label)],
                        ),
                    ),
                    cx,
                );
            }
        }
        cx.notify();
    });
}

impl ProfileEditorState {
    pub(crate) fn pick_block_asset(&mut self, asset: BlockAsset, cx: &mut Context<Self>) {
        let (block_id, remaining_slots) = if asset.targets_draft() {
            (String::new(), 1)
        } else {
            let Some(block) = self.selected_block() else {
                return;
            };
            let remaining_slots = match &block.content {
                ProfileBlockContent::Gallery { images, .. } => {
                    PROFILE_GALLERY_MAX_IMAGES.saturating_sub(images.len())
                }
                _ => 1,
            };
            (block.id, remaining_slots)
        };
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: asset == BlockAsset::GalleryImage,
            prompt: None,
        });
        cx.spawn(async move |state, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else {
                return;
            };
            for path in paths.into_iter().take(remaining_slots) {
                let is_wav = path
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("wav"));
                if asset == BlockAsset::ProfileMusic && is_wav {
                    cx.update(|cx| {
                        crate::components::toast::show_error(
                            t("settings:profile.inspector.wavNotSupported"),
                            cx,
                        )
                    });
                    continue;
                }
                upload_one(&state, asset, &block_id, path, cx).await;
            }
        })
        .detach();
    }
}
