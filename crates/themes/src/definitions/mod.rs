mod abyssal_nocturne;
mod arcane_midnight;
mod arcane_sunrise;
mod blood_moon_serenade;
mod cemetery_dawn;
mod chrome_veil;
mod crimson_lament;
mod eternal_mourning;
mod ethereal_whisper;
mod floral_radiance;
mod fog_of_despair;
mod forest_day;
mod forest_day_gradient;
mod forest_night;
mod forest_night_gradient;
mod gravestone_chill;
mod graveyard_whispers;
mod grunge_industrial;
mod haunted_aesthetic;
mod melancholy_romance;
mod midnight_elegance;
mod mist_of_hope;
mod mourning_mist;
mod mystic_aurora;
mod nocturnal_abyss;
mod noir_elegy;
mod obsidian_requiem;
mod ocean_reverie;
mod phantom_grace;
mod phantom_mist;
mod rose_dusk;
mod rose_requiem;
mod rust_aurora;
mod rust_requiem;
mod rust_revival;
mod serene_horizon;
mod shadowheart;
mod silver_dawn;
mod spectral_veil;
mod steel_shadow;
mod tranquil_depths;
mod twilight_elegy;
mod velvet_dream;
mod velvet_lullaby;
mod victorian_bloom;
mod vintage_sorrow;
mod violet_nocturne;
mod witching_hour;

pub use abyssal_nocturne::ABYSSAL_NOCTURNE_DEFINITION;
pub use arcane_midnight::ARCANE_MIDNIGHT_DEFINITION;
pub use arcane_sunrise::ARCANE_SUNRISE_DEFINITION;
pub use blood_moon_serenade::BLOOD_MOON_SERENADE_DEFINITION;
pub use cemetery_dawn::CEMETERY_DAWN_DEFINITION;
pub use chrome_veil::CHROME_VEIL_DEFINITION;
pub use crimson_lament::CRIMSON_LAMENT_DEFINITION;
pub use eternal_mourning::ETERNAL_MOURNING_DEFINITION;
pub use ethereal_whisper::ETHEREAL_WHISPER_DEFINITION;
pub use floral_radiance::FLORAL_RADIANCE_DEFINITION;
pub use fog_of_despair::FOG_OF_DESPAIR_DEFINITION;
pub use forest_day::FOREST_DAY_DEFINITION;
pub use forest_day_gradient::FOREST_DAY_GRADIENT_DEFINITION;
pub use forest_night::FOREST_NIGHT_DEFINITION;
pub use forest_night_gradient::FOREST_NIGHT_GRADIENT_DEFINITION;
pub use gravestone_chill::GRAVESTONE_CHILL_DEFINITION;
pub use graveyard_whispers::GRAVEYARD_WHISPERS_DEFINITION;
pub use grunge_industrial::GRUNGE_INDUSTRIAL_DEFINITION;
pub use haunted_aesthetic::HAUNTED_AESTHETIC_DEFINITION;
pub use melancholy_romance::MELANCHOLY_ROMANCE_DEFINITION;
pub use midnight_elegance::MIDNIGHT_ELEGANCE_DEFINITION;
pub use mist_of_hope::MIST_OF_HOPE_DEFINITION;
pub use mourning_mist::MOURNING_MIST_DEFINITION;
pub use mystic_aurora::MYSTIC_AURORA_DEFINITION;
pub use nocturnal_abyss::NOCTURNAL_ABYSS_DEFINITION;
pub use noir_elegy::NOIR_ELEGY_DEFINITION;
pub use obsidian_requiem::OBSIDIAN_REQUIEM_DEFINITION;
pub use ocean_reverie::OCEAN_REVERIE_DEFINITION;
pub use phantom_grace::PHANTOM_GRACE_DEFINITION;
pub use phantom_mist::PHANTOM_MIST_DEFINITION;
pub use rose_dusk::ROSE_DUSK_DEFINITION;
pub use rose_requiem::ROSE_REQUIEM_DEFINITION;
pub use rust_aurora::RUST_AURORA_DEFINITION;
pub use rust_requiem::RUST_REQUIEM_DEFINITION;
pub use rust_revival::RUST_REVIVAL_DEFINITION;
pub use serene_horizon::SERENE_HORIZON_DEFINITION;
pub use shadowheart::SHADOWHEART_DEFINITION;
pub use silver_dawn::SILVER_DAWN_DEFINITION;
pub use spectral_veil::SPECTRAL_VEIL_DEFINITION;
pub use steel_shadow::STEEL_SHADOW_DEFINITION;
pub use tranquil_depths::TRANQUIL_DEPTHS_DEFINITION;
pub use twilight_elegy::TWILIGHT_ELEGY_DEFINITION;
pub use velvet_dream::VELVET_DREAM_DEFINITION;
pub use velvet_lullaby::VELVET_LULLABY_DEFINITION;
pub use victorian_bloom::VICTORIAN_BLOOM_DEFINITION;
pub use vintage_sorrow::VINTAGE_SORROW_DEFINITION;
pub use violet_nocturne::VIOLET_NOCTURNE_DEFINITION;
pub use witching_hour::WITCHING_HOUR_DEFINITION;

use crate::types::ThemeDefinition;

pub const DARK_BUILT_IN_THEME_IDS: &[&str] = &[
    "crimsonLament",
    "eternalMourning",
    "fogOfDespair",
    "forestNight",
    "graveyardWhispers",
    "grungeIndustrial",
    "hauntedAesthetic",
    "melancholyRomance",
    "nocturnalAbyss",
    "shadowheart",
    "witchingHour",
    "midnightElegance",
    "abyssalNocturne",
    "arcaneMidnight",
    "bloodMoonSerenade",
    "forestNightGradient",
    "gravestoneChill",
    "noirElegy",
    "phantomMist",
    "rustRequiem",
    "spectralVeil",
    "steelShadow",
    "obsidianRequiem",
    "vintageSorrow",
];

pub const LIGHT_BUILT_IN_THEME_IDS: &[&str] = &[
    "etherealWhisper",
    "floralRadiance",
    "forestDayGradient",
    "mourningMist",
    "mysticAurora",
    "roseDusk",
    "rustAurora",
    "sereneHorizon",
    "silverDawn",
    "tranquilDepths",
    "velvetDream",
    "violetNocturne",
    "baseLight",
    "arcaneSunrise",
    "cemeteryDawn",
    "chromeVeil",
    "forestDay",
    "mistOfHope",
    "oceanReverie",
    "phantomGrace",
    "roseRequiem",
    "rustRevival",
    "twilightElegy",
    "velvetLullaby",
    "victorianBloom",
];

pub const BUILT_IN_THEME_DEFINITIONS: &[ThemeDefinition] = &[
    ABYSSAL_NOCTURNE_DEFINITION,
    ARCANE_MIDNIGHT_DEFINITION,
    ARCANE_SUNRISE_DEFINITION,
    BLOOD_MOON_SERENADE_DEFINITION,
    CEMETERY_DAWN_DEFINITION,
    CHROME_VEIL_DEFINITION,
    CRIMSON_LAMENT_DEFINITION,
    ETERNAL_MOURNING_DEFINITION,
    ETHEREAL_WHISPER_DEFINITION,
    FLORAL_RADIANCE_DEFINITION,
    FOG_OF_DESPAIR_DEFINITION,
    FOREST_DAY_DEFINITION,
    FOREST_DAY_GRADIENT_DEFINITION,
    FOREST_NIGHT_DEFINITION,
    FOREST_NIGHT_GRADIENT_DEFINITION,
    GRAVESTONE_CHILL_DEFINITION,
    GRAVEYARD_WHISPERS_DEFINITION,
    GRUNGE_INDUSTRIAL_DEFINITION,
    HAUNTED_AESTHETIC_DEFINITION,
    MELANCHOLY_ROMANCE_DEFINITION,
    MIDNIGHT_ELEGANCE_DEFINITION,
    MIST_OF_HOPE_DEFINITION,
    MOURNING_MIST_DEFINITION,
    MYSTIC_AURORA_DEFINITION,
    NOCTURNAL_ABYSS_DEFINITION,
    NOIR_ELEGY_DEFINITION,
    OBSIDIAN_REQUIEM_DEFINITION,
    OCEAN_REVERIE_DEFINITION,
    PHANTOM_GRACE_DEFINITION,
    PHANTOM_MIST_DEFINITION,
    ROSE_DUSK_DEFINITION,
    ROSE_REQUIEM_DEFINITION,
    RUST_AURORA_DEFINITION,
    RUST_REQUIEM_DEFINITION,
    RUST_REVIVAL_DEFINITION,
    SHADOWHEART_DEFINITION,
    SILVER_DAWN_DEFINITION,
    SPECTRAL_VEIL_DEFINITION,
    STEEL_SHADOW_DEFINITION,
    TRANQUIL_DEPTHS_DEFINITION,
    TWILIGHT_ELEGY_DEFINITION,
    VELVET_DREAM_DEFINITION,
    VELVET_LULLABY_DEFINITION,
    VICTORIAN_BLOOM_DEFINITION,
    VINTAGE_SORROW_DEFINITION,
    VIOLET_NOCTURNE_DEFINITION,
    WITCHING_HOUR_DEFINITION,
    SERENE_HORIZON_DEFINITION,
];

pub fn built_in_theme_definition_by_id(id: &str) -> Option<&'static ThemeDefinition> {
    BUILT_IN_THEME_DEFINITIONS
        .iter()
        .find(|definition| definition.id == id)
}
