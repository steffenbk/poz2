//! Optional local presentation for a selected custom army. No media enters SimWorld.
use crate::{
    SimResource,
    gui::{HudSeason, UiIconBank},
    lobby::LobbyState,
};
use anyhow::{Context, Result, ensure};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use poz2_art::MeshPartKind;
use serde::Deserialize;
use std::{collections::BTreeMap, io::Cursor, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Presentation {
    format: u8,
    #[serde(default)]
    icons: BTreeMap<String, String>,
    #[serde(default)]
    voices: BTreeMap<String, BTreeMap<String, Vec<String>>>,
    #[serde(default)]
    models: BTreeMap<String, String>,
    #[serde(default)]
    buildings: BTreeMap<String, String>,
    #[serde(default)]
    building_names: BTreeMap<String, String>,
    #[serde(default)]
    infantry: BTreeMap<String, String>,
}

pub struct Model {
    pub parts: Vec<(Handle<Mesh>, Handle<StandardMaterial>)>,
    pub roles: Vec<(MeshPartKind, [f32; 3])>,
}

#[derive(Resource, Default)]
pub struct ArmyMedia {
    selected: Option<(String, bool)>,
    pub infantry: BTreeMap<String, std::sync::Arc<crate::mod_rig::Infantry>>,
    pub building_names: BTreeMap<String, String>,
    pub buildings: BTreeMap<String, Model>,
    pub models: BTreeMap<String, Model>,
    voices: BTreeMap<String, BTreeMap<String, Vec<Handle<AudioSource>>>>,
}

impl ArmyMedia {
    pub fn voice(&self, squad: &str, cue: &str) -> Option<&[Handle<AudioSource>]> {
        let lines = self.voices.get(squad)?;
        lines
            .get(cue)
            .or_else(|| lines.get("ack"))
            .map(Vec::as_slice)
    }
}

/// The sim emits both UnitReady and BuildingComplete for one structure.
/// Match the pair by time and location without changing simulation or replay data.
pub fn paired_ready(world: &poz2_sim::SimWorld, ev: &poz2_sim::SimEvent) -> bool {
    use poz2_sim::SimEventKind as E;
    ev.kind == E::UnitReady
        && world.events.iter().any(|e| {
            e.kind == E::BuildingComplete
                && e.team == ev.team
                && e.tick == ev.tick
                && e.x == ev.x
                && e.z == ev.z
                && ev.label.trim_end_matches('!') == e.label
        })
}

pub fn completion(
    media: Option<&ArmyMedia>,
    world: &poz2_sim::SimWorld,
    owner: u8,
    ev: &poz2_sim::SimEvent,
) -> Option<String> {
    if ev.kind != poz2_sim::SimEventKind::BuildingComplete {
        return None;
    }
    let names = &media?.building_names;
    let b = world
        .buildings
        .iter()
        .find(|b| b.owner == owner && b.team == ev.team && b.x == ev.x && b.z == ev.z)?;
    let label = names.get(&format!("{:?}", b.kind))?;
    Some(format!("{label} complete"))
}

fn safe(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

struct Folder<'a> {
    path: &'a Path,
    budget: u64,
}

impl Folder<'_> {
    fn read(&mut self, name: &str, ext: &str, max: u64) -> Result<Vec<u8>> {
        ensure!(safe(name) && name.ends_with(ext), "invalid media filename");
        let path = self.path.join(name);
        let meta = path.symlink_metadata()?;
        ensure!(
            meta.is_file() && meta.len() <= max.min(self.budget),
            "invalid media size or type"
        );
        self.budget -= meta.len();
        Ok(std::fs::read(path)?)
    }
}

fn png_image(bytes: &[u8], max: u32, ui: bool) -> Result<Image> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info()?;
    let (w, h) = reader.info().size();
    ensure!(w <= max && h <= max && w > 0 && h > 0, "oversized PNG");
    let mut buf = vec![0; reader.output_buffer_size().context("PNG size")?];
    let info = reader.next_frame(&mut buf)?;
    ensure!(info.width == w && info.height == h, "partial PNG");
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        _ => anyhow::bail!("expected RGB or RGBA PNG"),
    };
    if ui {
        Ok(crate::ui_chrome::ui_texture(w, h, rgba, false))
    } else {
        use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
        let mut image = Image::new(
            Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            rgba,
            TextureFormat::Rgba8UnormSrgb,
            default(),
        );
        crate::props::attach_mip_chain(&mut image, crate::props::MipMode::Color);
        image.sampler = crate::units::unit_sampler();
        Ok(image)
    }
}

pub(crate) fn embedded_texture(source: gltf::image::Source<'_>, blob: &[u8]) -> Result<Image> {
    let gltf::image::Source::View {
        view,
        mime_type: "image/png",
    } = source
    else {
        anyhow::bail!("expected embedded PNG")
    };
    png_image(
        blob.get(view.offset()..)
            .and_then(|s| s.get(..view.length()))
            .context("texture range")?,
        2048,
        false,
    )
}

fn checked_audio(bytes: Vec<u8>) -> Result<AudioSource> {
    let mut stream = lewton::inside_ogg::OggStreamReader::new(Cursor::new(&bytes))?;
    let rate = stream.ident_hdr.audio_sample_rate;
    let channels = stream.ident_hdr.audio_channels;
    ensure!(
        (8000..=48000).contains(&rate) && (1..=2).contains(&channels),
        "invalid voice format"
    );
    let mut samples = 0usize;
    while let Some(packet) = stream.read_dec_packet_itl()? {
        samples += packet.len();
        ensure!(
            samples <= rate as usize * channels as usize * 12,
            "voice clip over twelve seconds"
        );
    }
    ensure!(samples > 0, "empty voice");
    Ok(AudioSource {
        bytes: bytes.into(),
    })
}

/// A rigid GLB in metres with flat nodes, one embedded PNG and no external URIs.
/// Bake node transforms once and batch the geometry by body, turret and barrel.
fn model(
    bytes: &[u8],
    images: &mut Assets<Image>,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) -> Result<Model> {
    let glb = gltf::Gltf::from_slice(bytes)?;
    let blob = glb.blob.as_deref().context("missing embedded buffer")?;
    ensure!(
        glb.buffers().len() == 1 && glb.images().len() == 1 && glb.nodes().len() <= 128,
        "unsupported GLB layout"
    );
    let texture = embedded_texture(glb.images().next().unwrap().source(), blob)?;
    let pivot = |name: &str| {
        glb.nodes()
            .find(|n| n.name() == Some(name))
            .map(|n| n.transform().decomposed().0)
    };
    let axis = pivot("turret").or_else(|| pivot("mantlet"));
    let mut chunks = [Batch::default(), Batch::default(), Batch::default()];
    let mut remaining = 150_000usize;
    let mut indices_left = 600_000usize;
    for node in glb.nodes() {
        ensure!(
            node.children().len() == 0 && node.skin().is_none(),
            "needs flat unskinned nodes"
        );
        let Some(mesh) = node.mesh() else { continue };
        let name = node.name().unwrap_or("");
        let slot = if axis.is_none() {
            0
        } else if name == "barrel" || name.starts_with("gun_") {
            2
        } else if matches!(name, "turret" | "mantlet" | "mg_coax") {
            1
        } else {
            0
        };
        let transform = Mat4::from_cols_array_2d(&node.transform().matrix());
        let normal = transform.inverse().transpose();
        let batch = &mut chunks[slot];
        let offset = if slot == 0 {
            Vec3::ZERO
        } else {
            Vec3::from_array(axis.unwrap_or_default())
        };
        for p in mesh.primitives() {
            ensure!(
                p.mode() == gltf::mesh::Mode::Triangles,
                "expected triangles"
            );
            let reader = p.reader(|b| (b.index() == 0).then_some(blob));
            let positions = reader.read_positions().context("positions")?;
            let count = positions.len();
            ensure!(count <= remaining, "too many vertices");
            remaining -= count;
            let start = batch.positions.len() as u32;
            let normals = reader.read_normals().context("normals")?;
            let uv = reader.read_tex_coords(0).context("UVs")?.into_f32();
            ensure!(
                normals.len() == count && uv.len() == count,
                "incomplete vertex"
            );
            for ((pos, n), tex) in positions.zip(normals).zip(uv) {
                let v = transform.transform_point3(Vec3::from_array(pos)) - offset;
                let n = normal
                    .transform_vector3(Vec3::from_array(n))
                    .normalize_or_zero();
                ensure!(
                    v.is_finite()
                        && v.abs().max_element() <= 32.0
                        && n != Vec3::ZERO
                        && tex.iter().all(|f| f.is_finite()),
                    "bad vertex"
                );
                batch.positions.push(v.to_array());
                batch.normals.push(n.to_array());
                batch.uv.push(tex);
            }
            let indices = reader.read_indices().context("indices")?.into_u32();
            ensure!(
                indices.len() <= indices_left && indices.len().is_multiple_of(3),
                "invalid triangle count"
            );
            indices_left -= indices.len();
            for i in indices {
                ensure!((i as usize) < count, "index out of bounds");
                batch.indices.push(start + i);
            }
        }
    }
    ensure!(!chunks[0].indices.is_empty(), "missing body");
    let mat = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(texture)),
        perceptual_roughness: 0.78,
        cull_mode: None,
        double_sided: true,
        ..default()
    });
    let mut out = Model {
        parts: vec![],
        roles: vec![],
    };
    for (group, b) in [
        MeshPartKind::Body,
        MeshPartKind::Turret,
        MeshPartKind::Barrel,
    ]
    .into_iter()
    .zip(chunks)
    {
        if b.indices.is_empty() {
            continue;
        }
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, b.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, b.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, b.uv)
            .with_inserted_indices(Indices::U32(b.indices));
        out.parts.push((meshes.add(mesh), mat.clone()));
        out.roles.push((group, axis.unwrap_or_default()));
    }
    Ok(out)
}

#[derive(Default)]
struct Batch {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct MediaAssets<'w> {
    icons: ResMut<'w, UiIconBank>,
    images: ResMut<'w, Assets<Image>>,
    audio: ResMut<'w, Assets<AudioSource>>,
    meshes: ResMut<'w, Assets<Mesh>>,
    poses: ResMut<'w, Assets<bevy::render::mesh::skinning::SkinnedMeshInverseBindposes>>,
    library: Option<Res<'w, crate::units::UnitRenderLibrary>>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
}

fn attempt<T>(file: &str, load: impl FnOnce() -> Result<T>) -> Option<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(load)) {
        Ok(Ok(v)) => Some(v),
        Ok(Err(e)) => {
            warn!("Skipping mod media {file}: {e}");
            None
        }
        Err(_) => {
            warn!("Invalid mod media {file}");
            None
        }
    }
}

fn load(
    path: &Path,
    id: &str,
    winter: bool,
    out: &mut ArmyMedia,
    assets: &mut MediaAssets,
) -> Result<()> {
    ensure!(
        safe(id) && !path.symlink_metadata()?.is_symlink(),
        "invalid media directory"
    );
    let mut dir = Folder {
        path,
        budget: 192 * 1024 * 1024,
    };
    let spec: Presentation =
        serde_json::from_slice(&dir.read(&format!("{id}.json"), ".json", 256 * 1024)?)?;
    ensure!(
        spec.format == 1
            && spec.icons.len() <= 180
            && spec.voices.len() <= 64
            && spec.models.len() <= 16
            && spec.infantry.len() <= 32
            && spec.buildings.len() <= 5
            && spec.building_names.len() <= 5
            && spec
                .building_names
                .values()
                .all(|s| !s.trim().is_empty() && s.len() <= 64 && !s.chars().any(char::is_control)),
        "unsupported media layout"
    );
    out.building_names.extend(spec.building_names);
    for (key, file) in &spec.icons {
        if !safe(key) || key.ends_with(".winter") {
            continue;
        }
        let file = if winter {
            spec.icons.get(&format!("{key}.winter")).unwrap_or(file)
        } else {
            file
        };
        if let Some(img) = attempt(file, || {
            png_image(&dir.read(file, ".png", 2 << 20)?, 512, true)
        }) {
            assets
                .icons
                .handles
                .insert(format!("media:{key}"), assets.images.add(img));
        }
    }
    let mut seen = BTreeMap::<String, Option<Handle<AudioSource>>>::new();
    for (id, lines) in spec.voices {
        for (cue, files) in lines {
            let clips: Vec<_> = files
                .into_iter()
                .take(12)
                .filter_map(|name| {
                    seen.entry(name.clone())
                        .or_insert_with(|| {
                            attempt(&name, || {
                                Ok(assets.audio.add(checked_audio(dir.read(
                                    &name,
                                    ".ogg",
                                    2 << 20,
                                )?)?))
                            })
                        })
                        .clone()
                })
                .collect();
            if !clips.is_empty() {
                out.voices.entry(id.clone()).or_default().insert(cue, clips);
            }
        }
    }
    for (squad, file) in spec.models {
        if let Some(m) = attempt(&file, || {
            model(
                &dir.read(&file, ".glb", 12 << 20)?,
                &mut assets.images,
                &mut assets.meshes,
                &mut assets.materials,
            )
        }) {
            out.models.insert(squad, m);
        }
    }
    for (squad, file) in spec.buildings {
        if let Some(m) = attempt(&file, || {
            model(
                &dir.read(&file, ".glb", 12 << 20)?,
                &mut assets.images,
                &mut assets.meshes,
                &mut assets.materials,
            )
        }) {
            out.buildings.insert(squad, m);
        }
    }
    let mut cache = BTreeMap::new();
    for (squad, file) in spec.infantry {
        if let Some(existing) = cache.get(&file) {
            out.infantry.insert(squad, std::sync::Arc::clone(existing));
        } else if let Some(rig) = attempt(&file, || {
            let source = crate::mod_rig::decode(&dir.read(&file, ".glb", 8 << 20)?)?;
            Ok(crate::mod_rig::upload(
                source,
                assets.library.as_deref(),
                &mut assets.meshes,
                &mut assets.materials,
                &mut assets.images,
                &mut assets.poses,
            ))
        }) {
            if assets.library.is_some() && rig.skins.is_empty() {
                warn!("No compatible animation skeleton for {file}");
            }
            eprintln!(
                "Mod infantry {file}: {} compatible skeletons",
                rig.skins.len()
            );
            let rig = std::sync::Arc::new(rig);
            cache.insert(file, rig.clone());
            out.infantry.insert(squad, rig);
        }
    }
    Ok(())
}

pub fn sync(
    sim: Res<SimResource>,
    lobby: Res<LobbyState>,
    season: Option<Res<HudSeason>>,
    mut media: ResMut<ArmyMedia>,
    mut assets: MediaAssets,
) {
    let army = sim.world.player_custom_faction(sim.local_player_id);
    let winter = season.is_some_and(|s| s.winter);
    let selected = army.map(|a| (a.id.as_str(), winter));
    if media.selected.as_ref().map(|(id, w)| (id.as_str(), *w)) == selected {
        return;
    }
    assets.icons.handles.retain(|k, _| !k.starts_with("media:"));
    *media = ArmyMedia::default();
    let Some((id, _)) = selected else { return };
    if !safe(id) {
        return;
    }
    media.selected = Some((id.to_owned(), winter));
    for root in lobby.native_mods.active_roots() {
        let dir = root.join("media");
        if dir.join(format!("{id}.json")).is_file() {
            attempt(id, || load(&dir, id, winter, &mut media, &mut assets));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::audio::Decodable;
    use bevy::ecs::system::SystemState;

    #[test]
    fn unsafe_names_and_invalid_media_are_rejected() {
        for name in ["..", "../file", "C:/file", ".hidden", "a\\b", "/abs"] {
            assert!(!safe(name));
        }
        assert!(safe("unit_1.ogg"));
        assert!(checked_audio(vec![0; 64]).is_err());
        assert!(png_image(&[0; 12], 512, true).is_err());
    }

    #[test]
    fn custom_army_media_decodes_in_both_seasons() {
        let Some(root) = std::env::var_os("POZ2_TEST_ARMY_DIR") else {
            return;
        };
        let path = Path::new(&root).join("media");
        if !path.exists() {
            return;
        }
        let pack = poz2_vfs::NativeModPack::load(Path::new(&root)).unwrap();
        let mut db = poz2_sim::ArmyStatsDb::defaults();
        db.apply_mod_pack(&pack).unwrap();
        let def = db.mods.custom_factions.iter().next().unwrap();
        let raw = std::fs::read(path.join(format!("{}.json", def.id))).unwrap();
        let spec: Presentation = serde_json::from_slice(&raw).unwrap();
        for winter in [false, true] {
            let mut world = World::new();
            world.init_resource::<UiIconBank>();
            world.init_resource::<Assets<Image>>();
            world.init_resource::<Assets<AudioSource>>();
            world.init_resource::<Assets<Mesh>>();
            world.init_resource::<Assets<StandardMaterial>>();
            world
                .init_resource::<Assets<bevy::render::mesh::skinning::SkinnedMeshInverseBindposes>>(
                );
            let mut params = SystemState::<MediaAssets>::new(&mut world);
            let mut assets = params.get_mut(&mut world);
            let mut media = ArmyMedia::default();
            load(&path, &def.id, winter, &mut media, &mut assets).unwrap();
            assert_eq!(spec.models.len(), media.models.len());
            assert_eq!(spec.infantry.len(), media.infantry.len());
            for (squad, file) in &spec.infantry {
                let rig = &media.infantry[squad];
                let mesh = assets.meshes.get(&rig.mesh).unwrap();
                let material = assets.materials.get(&rig.material).unwrap();
                let source = gltf::Gltf::open(path.join(file)).unwrap();
                assert_eq!(
                    source.images().len() == 1,
                    material.base_color_texture.is_some()
                );
                if let Some(handle) = &material.base_color_texture {
                    assert!(mesh.contains_attribute(Mesh::ATTRIBUTE_UV_0));
                    let desc = &assets.images.get(handle).unwrap().texture_descriptor;
                    assert_eq!(
                        desc.mip_level_count,
                        desc.size.width.max(desc.size.height).ilog2() + 1
                    );
                }
            }
            assert_eq!(spec.buildings.len(), media.buildings.len());
            assert_eq!(spec.building_names, media.building_names);
            for building in media.buildings.values() {
                assert!(!building.parts.is_empty());
            }
            for id in spec.models.keys() {
                let bp = db.squad_blueprint(id).unwrap();
                assert!(
                    bp.role.is_vehicle()
                        || crate::units::UnitArtKind::crew_weapon_for_retail_squad(
                            def.base_faction.code(),
                            bp.role,
                            &db.mods.added_squads[id],
                            bp.weapon.is_mortar
                        )
                        .is_some(),
                    "{id}"
                );
                for (mesh, mat) in &media.models[id].parts {
                    assert!(assets.meshes.get(mesh).unwrap().count_vertices() > 0);
                    assert!(
                        assets
                            .materials
                            .get(mat)
                            .unwrap()
                            .base_color_texture
                            .is_some()
                    );
                }
            }
            for key in spec.icons.keys().filter(|s| !s.ends_with(".winter")) {
                assert!(assets.icons.get(&format!("media:{key}")).is_some(), "{key}");
            }
            for (id, cues) in &spec.voices {
                for (cue, files) in cues {
                    let handles = &media.voices[id][cue];
                    assert_eq!(files.len(), handles.len());
                    for h in handles {
                        assert!(assets.audio.get(h).unwrap().decoder().next().is_some());
                    }
                }
            }
        }
    }
}
