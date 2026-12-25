use std::{
    error::Error,
    fs,
    io::BufWriter,
    path::{Path, PathBuf},
};

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    window::WindowResolution,
};
use image::codecs::jpeg::JpegEncoder;
use serde::{Deserialize, Serialize};

use sauw::game::{
    assets::worldgen::{BiomeAsset, BiomeMapperAsset, LayerMapperAsset, NoiseSettingsAsset},
    registry::biome_registry::BiomeId,
    world::{
        config::WorldSeed,
        generator::{
            chunk_data::{climate, height},
            mappers::{BiomeMapper, LayerMapper, biome::BiomeMapperRule, layer::Layer},
            noise::{NoiseSettings, WorldNoise},
        },
        sphere::WRAPPED_NOISE_RADIUS,
    },
};

const PREVIEW_WIDTH: u32 = 512;
const PREVIEW_HEIGHT: u32 = 256;
const PREVIEW_DISPLAY_WIDTH: f32 = 640.0;
const PREVIEW_DISPLAY_HEIGHT: f32 = 320.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SettingsPage {
    Noise,
    Layers,
    BiomeRules,
    Biomes,
}

impl SettingsPage {
    fn next(self, direction: i32) -> Self {
        let pages = [Self::Noise, Self::Layers, Self::BiomeRules, Self::Biomes];
        let index = pages.iter().position(|page| *page == self).unwrap_or(0) as i32;
        pages[(index + direction).rem_euclid(pages.len() as i32) as usize]
    }

    fn label(self) -> &'static str {
        match self {
            Self::Noise => "Noise",
            Self::Layers => "Layers",
            Self::BiomeRules => "Biome rules",
            Self::Biomes => "Biome settings",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RenderMode {
    Biomes,
    Surfaces,
    Objects,
    Elevation,
    Temperature,
    Humidity,
}

impl RenderMode {
    fn next(self) -> Self {
        match self {
            Self::Biomes => Self::Surfaces,
            Self::Surfaces => Self::Objects,
            Self::Objects => Self::Elevation,
            Self::Elevation => Self::Temperature,
            Self::Temperature => Self::Humidity,
            Self::Humidity => Self::Biomes,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Biomes => "biomes",
            Self::Surfaces => "surface blocks",
            Self::Objects => "object chances",
            Self::Elevation => "elevation",
            Self::Temperature => "temperature",
            Self::Humidity => "humidity",
        }
    }
}

struct ProjectConfig {
    seed: WorldSeed,
    noise: NoiseSettingsAsset,
    layers: LayerMapperAsset,
    biome_mapper: BiomeMapperAsset,
    biomes: Vec<BiomeAsset>,
}

impl ProjectConfig {
    fn load(worldgen_dir: &Path) -> Result<Self, Box<dyn Error>> {
        let noise = read_json(worldgen_dir.join("settings.noise"))?;
        let layers = read_json(worldgen_dir.join("layer.lmap"))?;
        let biome_mapper = read_json(worldgen_dir.join("biome.bmap"))?;
        let biome_dir = worldgen_dir.join("biome");
        let mut biome_paths = fs::read_dir(&biome_dir)?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "biome"))
            .collect::<Vec<_>>();
        biome_paths.sort();
        let biomes = biome_paths
            .into_iter()
            .map(read_json)
            .collect::<Result<Vec<_>, _>>()?;
        let config = Self {
            seed: WorldSeed::default(),
            noise,
            layers,
            biome_mapper,
            biomes,
        };
        config.validate()?;
        Ok(config)
    }

    fn validate(&self) -> Result<(), Box<dyn Error>> {
        if self.layers.layers.is_empty() {
            return Err("worldgen config contains no layers".into());
        }
        if self.biomes.is_empty() {
            return Err("worldgen config contains no biomes".into());
        }
        let noise_values = [
            self.noise.height_scale,
            self.noise.temperature_scale,
            self.noise.humidity_scale,
            self.noise.continent_frequency,
            self.noise.continent_strength,
            self.noise.sea_level,
        ];
        if noise_values.iter().any(|value| !value.is_finite())
            || self.noise.height_scale <= 0.0
            || self.noise.temperature_scale <= 0.0
            || self.noise.humidity_scale <= 0.0
            || self.noise.continent_frequency <= 0.0
            || self.noise.continent_strength < 0.0
            || !(0.0..=1.0).contains(&self.noise.sea_level)
        {
            return Err("noise settings contain an invalid value".into());
        }
        let mut layer_ranges = Vec::with_capacity(self.layers.layers.len());
        for (index, layer) in self.layers.layers.iter().enumerate() {
            let [min, max] = layer.height;
            if layer.name.is_empty()
                || self.layers.layers[..index]
                    .iter()
                    .any(|previous| previous.name == layer.name)
            {
                return Err(format!("layer name `{}` is empty or duplicated", layer.name).into());
            }
            if !min.is_finite() || !max.is_finite() || min < 0.0 || max > 1.0 || min > max {
                return Err(format!("layer `{}` has an invalid height range", layer.name).into());
            }
            layer_ranges.push((min, max));
        }
        layer_ranges.sort_by(|left, right| left.0.total_cmp(&right.0));
        if layer_ranges[0].0 > 0.0
            || layer_ranges.last().is_some_and(|range| range.1 < 1.0)
            || layer_ranges.windows(2).any(|pair| pair[1].0 > pair[0].1)
        {
            return Err("layer height ranges must continuously cover 0.0..=1.0".into());
        }
        for (index, biome) in self.biomes.iter().enumerate() {
            if biome.id.is_empty()
                || !biome
                    .id
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
                || self.biomes[..index]
                    .iter()
                    .any(|previous| previous.id == biome.id)
            {
                return Err(format!("biome id `{}` is invalid or duplicated", biome.id).into());
            }
            if let Some(objects) = &biome.objects {
                if objects.iter().any(|object| {
                    !object.chance.is_finite() || !(0.0..=1.0).contains(&object.chance)
                }) {
                    return Err(format!("biome `{}` has an invalid object chance", biome.id).into());
                }
            }
        }
        for rule in &self.biome_mapper.rules {
            if !self.biomes.iter().any(|biome| biome.id == rule.biome) {
                return Err(format!("biome rule references unknown biome `{}`", rule.biome).into());
            }
            if !self
                .layers
                .layers
                .iter()
                .any(|layer| layer.name == rule.layer)
            {
                return Err(format!("biome rule references unknown layer `{}`", rule.layer).into());
            }
            for range in [rule.temperature, rule.humidity].into_iter().flatten() {
                if !range[0].is_finite()
                    || !range[1].is_finite()
                    || range[0] < 0.0
                    || range[1] > 1.0
                    || range[0] > range[1]
                {
                    return Err(format!(
                        "biome rule for `{}` has an invalid climate range",
                        rule.biome
                    )
                    .into());
                }
            }
        }
        for layer in &self.layers.layers {
            let has_fallback = self.biome_mapper.rules.iter().any(|rule| {
                rule.layer == layer.name
                    && rule
                        .temperature
                        .is_none_or(|range| range[0] <= 0.0 && range[1] >= 1.0)
                    && rule
                        .humidity
                        .is_none_or(|range| range[0] <= 0.0 && range[1] >= 1.0)
            });
            if !has_fallback {
                return Err(format!(
                    "layer `{}` has no biome rule covering the full climate range",
                    layer.name
                )
                .into());
            }
        }
        Ok(())
    }

    fn save(&self, worldgen_dir: &Path) -> Result<(), Box<dyn Error>> {
        self.validate()?;
        fs::create_dir_all(worldgen_dir.join("biome"))?;
        write_json(worldgen_dir.join("settings.noise"), &self.noise)?;
        write_json(worldgen_dir.join("layer.lmap"), &self.layers)?;
        write_json(worldgen_dir.join("biome.bmap"), &self.biome_mapper)?;
        for biome in &self.biomes {
            write_json(
                worldgen_dir
                    .join("biome")
                    .join(format!("{}.biome", biome.id)),
                biome,
            )?;
        }
        Ok(())
    }

    fn runtime_mappers(&self) -> Result<(BiomeMapper, LayerMapper), Box<dyn Error>> {
        let layer_mapper = LayerMapper {
            layers: self
                .layers
                .layers
                .iter()
                .map(|layer| Layer {
                    name: layer.name.clone(),
                    height: (layer.height[0], layer.height[1]),
                })
                .collect(),
        };
        let rules = self
            .biome_mapper
            .rules
            .iter()
            .map(|rule| {
                let biome_id = self
                    .biomes
                    .iter()
                    .position(|biome| biome.id == rule.biome)
                    .ok_or_else(|| format!("unknown biome `{}`", rule.biome))?;
                let layer_id = layer_mapper
                    .layers
                    .iter()
                    .position(|layer| layer.name == rule.layer)
                    .ok_or_else(|| format!("unknown layer `{}`", rule.layer))?;
                Ok(BiomeMapperRule {
                    biome: BiomeId(biome_id as u16),
                    layer: sauw::game::world::generator::mappers::layer::LayerId(layer_id as u8),
                    temp: rule.temperature.map(|range| (range[0], range[1])),
                    humid: rule.humidity.map(|range| (range[0], range[1])),
                    priority: rule.priority,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok((BiomeMapper { rules }, layer_mapper))
    }

    fn pixels(&self, mode: RenderMode, width: u32, height: u32) -> Result<Vec<u8>, Box<dyn Error>> {
        self.validate()?;
        let (biome_mapper, layer_mapper) = self.runtime_mappers()?;
        let noise = WorldNoise::new(NoiseSettings {
            height_scale: self.noise.height_scale,
            temperature_scale: self.noise.temperature_scale,
            humidity_scale: self.noise.humidity_scale,
            continent_frequency: self.noise.continent_frequency,
            continent_strength: self.noise.continent_strength,
            sea_level: self.noise.sea_level,
            seed: self.seed.clone(),
        });
        let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
        for y in 0..height {
            let latitude = std::f64::consts::FRAC_PI_2
                - (y as f64 + 0.5) * std::f64::consts::PI / height as f64;
            let latitude_cosine = latitude.cos();
            for x in 0..width {
                let longitude =
                    (x as f64 + 0.5) * std::f64::consts::TAU / width as f64 - std::f64::consts::PI;
                let direction = Vec3::new(
                    (latitude_cosine * longitude.cos()) as f32,
                    (latitude_cosine * longitude.sin()) as f32,
                    latitude.sin() as f32,
                );
                let position = direction * WRAPPED_NOISE_RADIUS;
                let elevation = height::generate_surface(&noise, position);
                let cell_climate = climate::generate_surface(&noise, position, elevation);
                let biome = if matches!(
                    mode,
                    RenderMode::Biomes | RenderMode::Surfaces | RenderMode::Objects
                ) {
                    let layer = sauw::game::world::generator::chunk_data::layer::generate(
                        &layer_mapper,
                        elevation,
                    );
                    let biome_id = sauw::game::world::generator::chunk_data::biome::generate(
                        &biome_mapper,
                        layer,
                        cell_climate,
                    );
                    Some(&self.biomes[biome_id.0 as usize])
                } else {
                    None
                };
                let color = match mode {
                    RenderMode::Biomes => biome_color(&biome.unwrap().id),
                    RenderMode::Surfaces => block_color(&biome.unwrap().surface),
                    RenderMode::Objects => {
                        let biome = biome.unwrap();
                        let block = preview_object_block(biome, self.seed.0, x, y);
                        block_color(block)
                    }
                    RenderMode::Elevation => gradient_color(elevation),
                    RenderMode::Temperature => gradient_color(cell_climate.temp),
                    RenderMode::Humidity => gradient_color(cell_climate.humid),
                };
                rgba.extend_from_slice(&[color[0], color[1], color[2], 255]);
            }
        }
        Ok(rgba)
    }

    fn controls(&self, page: SettingsPage) -> Vec<Control> {
        let mut controls = vec![
            Control::number("Noise / height scale", ValueRef::NoiseHeight),
            Control::number("Noise / temperature scale", ValueRef::NoiseTemperature),
            Control::number("Noise / humidity scale", ValueRef::NoiseHumidity),
            Control::number(
                "Noise / continent frequency",
                ValueRef::NoiseContinentFrequency,
            ),
            Control::number(
                "Noise / continent strength",
                ValueRef::NoiseContinentStrength,
            ),
            Control::number("Noise / sea level", ValueRef::NoiseSeaLevel),
            Control::number("Generator / seed", ValueRef::Seed),
        ];
        for (index, layer) in self.layers.layers.iter().enumerate() {
            controls.push(Control::number(
                format!("Layer {} / min height", layer.name),
                ValueRef::LayerHeight { index, bound: 0 },
            ));
            controls.push(Control::number(
                format!("Layer {} / max height", layer.name),
                ValueRef::LayerHeight { index, bound: 1 },
            ));
        }
        for (index, rule) in self.biome_mapper.rules.iter().enumerate() {
            let prefix = format!("Rule {index} [{} / {}]", rule.biome, rule.layer);
            controls.push(Control::choice(
                format!("{prefix} / biome"),
                ValueRef::RuleBiome(index),
            ));
            controls.push(Control::choice(
                format!("{prefix} / layer"),
                ValueRef::RuleLayer(index),
            ));
            controls.push(Control::range(
                format!("{prefix} / temperature min"),
                ValueRef::RuleRange {
                    index,
                    climate: ClimateKind::Temperature,
                    bound: 0,
                },
            ));
            controls.push(Control::range(
                format!("{prefix} / temperature max"),
                ValueRef::RuleRange {
                    index,
                    climate: ClimateKind::Temperature,
                    bound: 1,
                },
            ));
            controls.push(Control::range(
                format!("{prefix} / humidity min"),
                ValueRef::RuleRange {
                    index,
                    climate: ClimateKind::Humidity,
                    bound: 0,
                },
            ));
            controls.push(Control::range(
                format!("{prefix} / humidity max"),
                ValueRef::RuleRange {
                    index,
                    climate: ClimateKind::Humidity,
                    bound: 1,
                },
            ));
            controls.push(Control::number(
                format!("{prefix} / priority"),
                ValueRef::RulePriority(index),
            ));
        }
        for (biome_index, biome) in self.biomes.iter().enumerate() {
            controls.push(Control::choice(
                format!("Biome {} / surface block", biome.id),
                ValueRef::BiomeSurface(biome_index),
            ));
            if let Some(objects) = &biome.objects {
                for (object_index, object) in objects.iter().enumerate() {
                    controls.push(Control::choice(
                        format!(
                            "Biome {} / object {object_index} ({}) block",
                            biome.id, object.block
                        ),
                        ValueRef::ObjectBlock {
                            biome: biome_index,
                            object: object_index,
                        },
                    ));
                    controls.push(Control::number(
                        format!(
                            "Biome {} / object {object_index} ({}) chance",
                            biome.id, object.block
                        ),
                        ValueRef::ObjectChance {
                            biome: biome_index,
                            object: object_index,
                        },
                    ));
                }
            }
        }
        controls
            .into_iter()
            .filter(|control| control.value.page() == page)
            .collect()
    }

    fn value(&self, reference: &ValueRef) -> String {
        match *reference {
            ValueRef::NoiseHeight => format_float(self.noise.height_scale),
            ValueRef::NoiseTemperature => format_float(self.noise.temperature_scale),
            ValueRef::NoiseHumidity => format_float(self.noise.humidity_scale),
            ValueRef::NoiseContinentFrequency => format_float(self.noise.continent_frequency),
            ValueRef::NoiseContinentStrength => format_float(self.noise.continent_strength),
            ValueRef::NoiseSeaLevel => format_float(self.noise.sea_level),
            ValueRef::Seed => self.seed.0.to_string(),
            ValueRef::LayerHeight { index, bound } => {
                format_float(self.layers.layers[index].height[bound])
            }
            ValueRef::RuleBiome(index) => self.biome_mapper.rules[index].biome.clone(),
            ValueRef::RuleLayer(index) => self.biome_mapper.rules[index].layer.clone(),
            ValueRef::RuleRange {
                index,
                climate,
                bound,
            } => {
                let range = match climate {
                    ClimateKind::Temperature => self.biome_mapper.rules[index].temperature,
                    ClimateKind::Humidity => self.biome_mapper.rules[index].humidity,
                };
                range.map_or_else(|| "(unset)".to_owned(), |range| format_float(range[bound]))
            }
            ValueRef::RulePriority(index) => self.biome_mapper.rules[index].priority.to_string(),
            ValueRef::BiomeSurface(index) => self.biomes[index].surface.clone(),
            ValueRef::ObjectBlock { biome, object } => self.biomes[biome].objects.as_ref().unwrap()
                [object]
                .block
                .clone(),
            ValueRef::ObjectChance { biome, object } => {
                format_float(self.biomes[biome].objects.as_ref().unwrap()[object].chance as f64)
            }
        }
    }

    fn set_number(&mut self, reference: &ValueRef, value: f64) {
        match *reference {
            ValueRef::NoiseHeight => self.noise.height_scale = value.max(0.01),
            ValueRef::NoiseTemperature => self.noise.temperature_scale = value.max(0.01),
            ValueRef::NoiseHumidity => self.noise.humidity_scale = value.max(0.01),
            ValueRef::NoiseContinentFrequency => self.noise.continent_frequency = value.max(0.01),
            ValueRef::NoiseContinentStrength => self.noise.continent_strength = value.max(0.0),
            ValueRef::NoiseSeaLevel => self.noise.sea_level = value.clamp(0.0, 1.0),
            ValueRef::Seed => self.seed.0 = value.max(0.0).min(u32::MAX as f64) as u32,
            ValueRef::LayerHeight { index, bound } => {
                let height = &mut self.layers.layers[index].height;
                height[bound] = value.clamp(0.0, 1.0);
                if height[0] > height[1] {
                    height[1 - bound] = height[bound];
                }
            }
            ValueRef::RuleRange {
                index,
                climate,
                bound,
            } => {
                let rule = &mut self.biome_mapper.rules[index];
                let range = match climate {
                    ClimateKind::Temperature => &mut rule.temperature,
                    ClimateKind::Humidity => &mut rule.humidity,
                };
                let mut pair = range.unwrap_or([0.0, 1.0]);
                pair[bound] = value.clamp(0.0, 1.0);
                if pair[0] > pair[1] {
                    pair[1 - bound] = pair[bound];
                }
                *range = Some(pair);
            }
            ValueRef::RulePriority(index) => {
                self.biome_mapper.rules[index].priority = value.max(0.0).min(u32::MAX as f64) as u32
            }
            ValueRef::ObjectChance { biome, object } => {
                self.biomes[biome].objects.as_mut().unwrap()[object].chance =
                    value.clamp(0.0, 1.0) as f32;
            }
            _ => {}
        }
    }

    fn clear_optional_range(&mut self, reference: &ValueRef) -> bool {
        let ValueRef::RuleRange { index, climate, .. } = *reference else {
            return false;
        };
        let rule = &mut self.biome_mapper.rules[index];
        let range = match climate {
            ClimateKind::Temperature => &mut rule.temperature,
            ClimateKind::Humidity => &mut rule.humidity,
        };
        let was_set = range.is_some();
        *range = None;
        was_set
    }

    fn cycle_choice(&mut self, reference: &ValueRef, direction: i32) {
        match *reference {
            ValueRef::RuleBiome(index) => {
                if let Some(next) = cycle_name(
                    &self
                        .biomes
                        .iter()
                        .map(|biome| biome.id.as_str())
                        .collect::<Vec<_>>(),
                    &self.biome_mapper.rules[index].biome,
                    direction,
                ) {
                    self.biome_mapper.rules[index].biome = next.to_owned();
                }
            }
            ValueRef::RuleLayer(index) => {
                if let Some(next) = cycle_name(
                    &self
                        .layers
                        .layers
                        .iter()
                        .map(|layer| layer.name.as_str())
                        .collect::<Vec<_>>(),
                    &self.biome_mapper.rules[index].layer,
                    direction,
                ) {
                    self.biome_mapper.rules[index].layer = next.to_owned();
                }
            }
            ValueRef::BiomeSurface(index) => {
                self.biomes[index].surface = cycle_block(&self.biomes[index].surface, direction);
            }
            ValueRef::ObjectBlock { biome, object } => {
                let current = self.biomes[biome].objects.as_ref().unwrap()[object]
                    .block
                    .clone();
                self.biomes[biome].objects.as_mut().unwrap()[object].block =
                    cycle_block(&current, direction);
            }
            _ => {}
        }
    }
}

fn cycle_name<'a>(items: &[&'a str], current: &str, direction: i32) -> Option<&'a str> {
    if items.is_empty() {
        return None;
    }
    let index = items.iter().position(|item| *item == current).unwrap_or(0) as i32;
    let next = (index + direction).rem_euclid(items.len() as i32) as usize;
    Some(items[next])
}

fn cycle_block(current: &str, direction: i32) -> String {
    const BLOCKS: &[&str] = &[
        "air", "grass", "tree", "flowers", "lily", "sand", "stone", "water", "cactus", "snow",
    ];
    cycle_name(BLOCKS, current, direction)
        .unwrap_or(current)
        .to_owned()
}

fn format_float(value: f64) -> String {
    format!("{value:.4}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}

fn read_json<T: for<'de> Deserialize<'de>>(path: PathBuf) -> Result<T, Box<dyn Error>> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}

fn write_json<T: Serialize>(path: PathBuf, value: &T) -> Result<(), Box<dyn Error>> {
    fs::write(path, serde_json::to_vec_pretty(value)?)?;
    Ok(())
}

fn biome_color(name: &str) -> [u8; 3] {
    let name = name.to_ascii_lowercase();
    if name.contains("ocean") || name.contains("water") {
        [42, 92, 168]
    } else if name.contains("snow") || name.contains("ice") || name.contains("tundra") {
        [224, 232, 238]
    } else if name.contains("desert") || name.contains("beach") {
        [218, 190, 111]
    } else if name.contains("forest") || name.contains("jungle") {
        [48, 119, 68]
    } else if name.contains("plains") || name.contains("grass") {
        [115, 166, 74]
    } else {
        let hash = name.bytes().fold(0x811c9dc5_u32, |hash, byte| {
            (hash ^ u32::from(byte)).wrapping_mul(0x01000193)
        });
        [
            72 + (hash & 0x7f) as u8,
            72 + ((hash >> 8) & 0x7f) as u8,
            72 + ((hash >> 16) & 0x7f) as u8,
        ]
    }
}

fn block_color(block: &str) -> [u8; 3] {
    match block {
        "water" => [40, 94, 177],
        "grass" => [112, 169, 74],
        "sand" => [222, 192, 111],
        "snow" => [232, 240, 246],
        "stone" => [126, 132, 140],
        "tree" => [37, 103, 57],
        "cactus" => [63, 132, 71],
        "flowers" => [224, 100, 144],
        "lily" => [94, 185, 160],
        "air" => [25, 30, 39],
        _ => biome_color(block),
    }
}

fn preview_object_block(biome: &BiomeAsset, seed: u32, x: u32, y: u32) -> &str {
    let Some(objects) = &biome.objects else {
        return &biome.surface;
    };
    let mut value = u64::from(seed) ^ (u64::from(x) << 32) ^ u64::from(y);
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^= value >> 31;
    let sample = (value >> 40) as f32 / (1_u32 << 24) as f32;
    let mut cumulative = 0.0;
    for object in objects {
        cumulative += object.chance;
        if sample < cumulative {
            return &object.block;
        }
    }
    &biome.surface
}

fn gradient_color(value: f64) -> [u8; 3] {
    let t = value.clamp(0.0, 1.0);
    let stops = [
        (0.0, [18.0, 28.0, 100.0]),
        (0.35, [42.0, 100.0, 170.0]),
        (0.5, [75.0, 166.0, 115.0]),
        (0.72, [170.0, 160.0, 100.0]),
        (1.0, [246.0, 246.0, 245.0]),
    ];
    let pair = stops
        .windows(2)
        .find(|pair| t <= pair[1].0)
        .unwrap_or(&stops[stops.len() - 2..]);
    let local = ((t - pair[0].0) / (pair[1].0 - pair[0].0)).clamp(0.0, 1.0);
    [
        (pair[0].1[0] + (pair[1].1[0] - pair[0].1[0]) * local) as u8,
        (pair[0].1[1] + (pair[1].1[1] - pair[0].1[1]) * local) as u8,
        (pair[0].1[2] + (pair[1].1[2] - pair[0].1[2]) * local) as u8,
    ]
}

pub fn render_to_jpg(
    worldgen_dir: &Path,
    output: &Path,
    width: u32,
    height: u32,
    seed: u32,
) -> Result<(), Box<dyn Error>> {
    if width == 0 || height == 0 || width > 8192 || height > 8192 {
        return Err("render dimensions must be between 1 and 8192 pixels".into());
    }
    let mut config = ProjectConfig::load(worldgen_dir)?;
    config.seed = WorldSeed(seed);
    let rgba = config.pixels(RenderMode::Biomes, width, height)?;
    let mut rgb = Vec::with_capacity(width as usize * height as usize * 3);
    for pixel in rgba.chunks_exact(4) {
        rgb.extend_from_slice(&pixel[..3]);
    }
    if let Some(parent) = output
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)?;
    }
    let mut writer = BufWriter::new(fs::File::create(output)?);
    JpegEncoder::new_with_quality(&mut writer, 95).encode(
        &rgb,
        width,
        height,
        image::ExtendedColorType::Rgb8,
    )?;
    Ok(())
}

#[derive(Clone, Copy)]
enum ClimateKind {
    Temperature,
    Humidity,
}

#[derive(Clone)]
enum ValueRef {
    NoiseHeight,
    NoiseTemperature,
    NoiseHumidity,
    NoiseContinentFrequency,
    NoiseContinentStrength,
    NoiseSeaLevel,
    Seed,
    LayerHeight {
        index: usize,
        bound: usize,
    },
    RuleBiome(usize),
    RuleLayer(usize),
    RuleRange {
        index: usize,
        climate: ClimateKind,
        bound: usize,
    },
    RulePriority(usize),
    BiomeSurface(usize),
    ObjectBlock {
        biome: usize,
        object: usize,
    },
    ObjectChance {
        biome: usize,
        object: usize,
    },
}

impl ValueRef {
    fn page(&self) -> SettingsPage {
        match self {
            Self::NoiseHeight
            | Self::NoiseTemperature
            | Self::NoiseHumidity
            | Self::NoiseContinentFrequency
            | Self::NoiseContinentStrength
            | Self::NoiseSeaLevel
            | Self::Seed => SettingsPage::Noise,
            Self::LayerHeight { .. } => SettingsPage::Layers,
            Self::RuleBiome(_)
            | Self::RuleLayer(_)
            | Self::RuleRange { .. }
            | Self::RulePriority(_) => SettingsPage::BiomeRules,
            Self::BiomeSurface(_) | Self::ObjectBlock { .. } | Self::ObjectChance { .. } => {
                SettingsPage::Biomes
            }
        }
    }
}

struct Control {
    label: String,
    value: ValueRef,
    choice: bool,
}

impl Control {
    fn number(label: impl Into<String>, value: ValueRef) -> Self {
        Self {
            label: label.into(),
            value,
            choice: false,
        }
    }

    fn range(label: impl Into<String>, value: ValueRef) -> Self {
        Self {
            label: label.into(),
            value,
            choice: false,
        }
    }

    fn choice(label: impl Into<String>, value: ValueRef) -> Self {
        Self {
            label: label.into(),
            value,
            choice: true,
        }
    }
}

#[derive(Resource)]
struct LiveState {
    config: ProjectConfig,
    worldgen_dir: PathBuf,
    page: SettingsPage,
    selected: usize,
    mode: RenderMode,
    input: String,
    input_active: bool,
    dirty: bool,
    status: String,
}

#[derive(Resource)]
struct PreviewImage(Handle<Image>);

#[derive(Component)]
struct EditorText;

fn setup_live(mut commands: Commands, mut images: ResMut<Assets<Image>>, state: Res<LiveState>) {
    let pixels = state
        .config
        .pixels(state.mode, PREVIEW_WIDTH, PREVIEW_HEIGHT)
        .unwrap_or_else(|error| {
            error!("Could not render preview: {error}");
            vec![0; (PREVIEW_WIDTH * PREVIEW_HEIGHT * 4) as usize]
        });
    let image = Image::new(
        Extent3d {
            width: PREVIEW_WIDTH,
            height: PREVIEW_HEIGHT,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    let image_handle = images.add(image);
    commands.insert_resource(PreviewImage(image_handle.clone()));
    commands.spawn(Camera2d);
    commands.spawn((
        Sprite {
            image: image_handle,
            custom_size: Some(Vec2::new(PREVIEW_DISPLAY_WIDTH, PREVIEW_DISPLAY_HEIGHT)),
            ..default()
        },
        Transform::from_xyz(-350.0, -10.0, 0.0),
    ));
    commands.spawn((
        Text::new(""),
        TextFont {
            font_size: 17.0,
            ..default()
        },
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(51.5),
            right: Val::Px(14.0),
            top: Val::Px(14.0),
            bottom: Val::Px(14.0),
            padding: UiRect::all(Val::Px(16.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.035, 0.045, 0.07, 0.94)),
        EditorText,
    ));
}

fn live_controls(
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<LiveState>,
    preview: Res<PreviewImage>,
    mut images: ResMut<Assets<Image>>,
    mut labels: Query<&mut Text, With<EditorText>>,
) {
    if keys.just_pressed(KeyCode::Tab) {
        let direction = if keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight) {
            -1
        } else {
            1
        };
        state.page = state.page.next(direction);
        state.selected = 0;
        state.input_active = false;
        state.input.clear();
    }
    let controls = state.config.controls(state.page);
    if controls.is_empty() {
        return;
    }
    let mut changed = false;
    if keys.just_pressed(KeyCode::ArrowDown) {
        state.selected = (state.selected + 1) % controls.len();
        state.input_active = false;
    }
    if keys.just_pressed(KeyCode::ArrowUp) {
        state.selected = (state.selected + controls.len() - 1) % controls.len();
        state.input_active = false;
    }
    if keys.just_pressed(KeyCode::KeyT) {
        state.input.clear();
        state.input_active = true;
    }
    if keys.just_pressed(KeyCode::Escape) {
        state.input_active = false;
        state.input.clear();
    }
    if state.input_active {
        for (key, character) in [
            (KeyCode::Digit0, '0'),
            (KeyCode::Digit1, '1'),
            (KeyCode::Digit2, '2'),
            (KeyCode::Digit3, '3'),
            (KeyCode::Digit4, '4'),
            (KeyCode::Digit5, '5'),
            (KeyCode::Digit6, '6'),
            (KeyCode::Digit7, '7'),
            (KeyCode::Digit8, '8'),
            (KeyCode::Digit9, '9'),
            (KeyCode::Numpad0, '0'),
            (KeyCode::Numpad1, '1'),
            (KeyCode::Numpad2, '2'),
            (KeyCode::Numpad3, '3'),
            (KeyCode::Numpad4, '4'),
            (KeyCode::Numpad5, '5'),
            (KeyCode::Numpad6, '6'),
            (KeyCode::Numpad7, '7'),
            (KeyCode::Numpad8, '8'),
            (KeyCode::Numpad9, '9'),
        ] {
            if keys.just_pressed(key) {
                state.input.push(character);
            }
        }
        if keys.just_pressed(KeyCode::Period) || keys.just_pressed(KeyCode::NumpadDecimal) {
            if !state.input.contains('.') {
                state.input.push('.');
            }
        }
        if keys.just_pressed(KeyCode::Minus) {
            if state.input.starts_with('-') {
                state.input.remove(0);
            } else {
                state.input.insert(0, '-');
            }
        }
        if keys.just_pressed(KeyCode::Backspace) {
            state.input.pop();
        }
        if keys.just_pressed(KeyCode::Enter) {
            if let Ok(value) = state.input.parse::<f64>() {
                let value_ref = controls[state.selected].value.clone();
                state.config.set_number(&value_ref, value);
                changed = true;
            }
            state.input_active = false;
            state.input.clear();
        }
    } else {
        if keys.just_pressed(KeyCode::KeyU) {
            let value_ref = controls[state.selected].value.clone();
            if state.config.clear_optional_range(&value_ref) {
                state.status = "Optional range removed; full climate range will match".to_owned();
                changed = true;
            }
        }
        let direction = if keys.just_pressed(KeyCode::ArrowRight) {
            1
        } else if keys.just_pressed(KeyCode::ArrowLeft) {
            -1
        } else {
            0
        };
        if direction != 0 {
            let selected = &controls[state.selected];
            if selected.choice {
                state.config.cycle_choice(&selected.value, direction);
            } else {
                let value_ref = selected.value.clone();
                let coarse = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
                let step = match value_ref {
                    ValueRef::NoiseHeight
                    | ValueRef::NoiseTemperature
                    | ValueRef::NoiseHumidity
                    | ValueRef::NoiseContinentFrequency => 0.1,
                    ValueRef::NoiseContinentStrength => 0.05,
                    ValueRef::Seed | ValueRef::RulePriority(_) => 1.0,
                    _ => 0.01,
                } * if coarse { 10.0 } else { 1.0 };
                let current = state
                    .config
                    .value(&value_ref)
                    .parse::<f64>()
                    .unwrap_or_else(|_| match value_ref {
                        ValueRef::RuleRange { bound: 1, .. } => 1.0,
                        _ => 0.0,
                    });
                state
                    .config
                    .set_number(&value_ref, current + direction as f64 * step);
            }
            changed = true;
        }
        if keys.just_pressed(KeyCode::PageUp) {
            state.selected = state.selected.saturating_sub(10);
        }
        if keys.just_pressed(KeyCode::PageDown) {
            state.selected = (state.selected + 10).min(controls.len() - 1);
        }
        if keys.just_pressed(KeyCode::KeyV) {
            state.mode = state.mode.next();
            changed = true;
        }
    }
    if keys.just_pressed(KeyCode::KeyE) {
        match state.config.save(&state.worldgen_dir) {
            Ok(()) => state.status = format!("Exported to {}", state.worldgen_dir.display()),
            Err(error) => state.status = format!("Export failed: {error}"),
        }
    }
    if keys.just_pressed(KeyCode::Digit1) && !state.input_active {
        state.mode = RenderMode::Biomes;
        changed = true;
    }
    if keys.just_pressed(KeyCode::Digit2) && !state.input_active {
        state.mode = RenderMode::Surfaces;
        changed = true;
    }
    if keys.just_pressed(KeyCode::Digit3) && !state.input_active {
        state.mode = RenderMode::Objects;
        changed = true;
    }
    if keys.just_pressed(KeyCode::Digit4) && !state.input_active {
        state.mode = RenderMode::Elevation;
        changed = true;
    }
    if keys.just_pressed(KeyCode::Digit5) && !state.input_active {
        state.mode = RenderMode::Temperature;
        changed = true;
    }
    if keys.just_pressed(KeyCode::Digit6) && !state.input_active {
        state.mode = RenderMode::Humidity;
        changed = true;
    }
    if changed {
        state.dirty = true;
    }
    if state.dirty {
        match state
            .config
            .pixels(state.mode, PREVIEW_WIDTH, PREVIEW_HEIGHT)
        {
            Ok(pixels) => {
                if let Some(image) = images.get_mut(&preview.0) {
                    image.data = Some(pixels);
                }
                state.status = "Preview updated".to_owned();
            }
            Err(error) => state.status = format!("Generation error: {error}"),
        }
        state.dirty = false;
    }
    let controls = state.config.controls(state.page);
    let start = state.selected.saturating_sub(5);
    let end = (start + 14).min(controls.len());
    let mut text = format!(
        "WORLDGEN LIVE  |  {}  |  preview: {}  |  field {}/{}\n\n",
        state.page.label(),
        state.mode.label(),
        state.selected + 1,
        controls.len()
    );
    for (index, control) in controls.iter().enumerate().take(end).skip(start) {
        let marker = if index == state.selected { ">" } else { " " };
        let value = if index == state.selected && state.input_active {
            format!("{}▏", state.input)
        } else {
            state.config.value(&control.value)
        };
        text.push_str(&format!("{marker} {:<42} {}\n", control.label, value));
    }
    text.push_str("\nTab / Shift+Tab: settings page   ↑/↓: select   PgUp/PgDn: jump\n←/→: change   Shift+←/→: larger step   T: type exact value\nEnter: apply typed value   Esc: cancel   U: remove optional range\n1 biomes  2 surfaces  3 objects  4 height  5 temp  6 humidity\nV: next preview   E: export settings into project\n\n");
    text.push_str(&state.status);
    if let Ok(mut label) = labels.single_mut() {
        label.0 = text;
    }
}

pub fn run_live(worldgen_dir: PathBuf, seed: u32) -> Result<(), Box<dyn Error>> {
    let mut config = ProjectConfig::load(&worldgen_dir)?;
    config.seed = WorldSeed(seed);
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(ImagePlugin::default_nearest())
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "World generator live".to_owned(),
                    resolution: WindowResolution::new(1400, 900),
                    ..default()
                }),
                ..default()
            }),
    )
    .insert_resource(LiveState {
        config,
        worldgen_dir,
        page: SettingsPage::Noise,
        selected: 0,
        mode: RenderMode::Biomes,
        input: String::new(),
        input_active: false,
        dirty: false,
        status: "Ready".to_owned(),
    })
    .add_systems(Startup, setup_live)
    .add_systems(Update, live_controls);
    app.run();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{PREVIEW_HEIGHT, PREVIEW_WIDTH, ProjectConfig, RenderMode, ValueRef};
    use std::path::Path;

    #[test]
    fn project_assets_render_a_biome_preview() {
        let project = ProjectConfig::load(Path::new("assets/worldgen")).unwrap();
        let biome_pixels = project.pixels(RenderMode::Biomes, 32, 16).unwrap();
        let surface_pixels = project.pixels(RenderMode::Surfaces, 32, 16).unwrap();
        let object_pixels = project.pixels(RenderMode::Objects, 32, 16).unwrap();
        assert_eq!(biome_pixels.len(), 32 * 16 * 4);
        assert_eq!(surface_pixels.len(), 32 * 16 * 4);
        assert_eq!(object_pixels.len(), 32 * 16 * 4);
        assert_ne!(biome_pixels, surface_pixels);
        assert_ne!(surface_pixels, object_pixels);
    }

    #[test]
    fn generator_seed_is_separate_from_noise_asset_and_changes_preview() {
        let mut project = ProjectConfig::load(Path::new("assets/worldgen")).unwrap();
        assert_eq!(project.seed.0, 0);
        assert!(
            serde_json::to_value(&project.noise)
                .unwrap()
                .get("seed")
                .is_none()
        );
        let original = project.pixels(RenderMode::Biomes, 64, 32).unwrap();
        project.set_number(&ValueRef::Seed, 42.0);
        assert_eq!(project.seed.0, 42);
        assert_ne!(
            original,
            project.pixels(RenderMode::Biomes, 64, 32).unwrap()
        );
    }

    #[test]
    fn preview_uses_clear_equirectangular_sampling() {
        assert_eq!(PREVIEW_WIDTH, PREVIEW_HEIGHT * 2);
        assert!(PREVIEW_WIDTH > 256);
    }
}
