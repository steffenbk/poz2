//! A pack supplies its own neutral skeleton and weighted mesh. Bone names are
//! animation sockets. The player's animation library supplies the moving joints.
use crate::units::{SubmeshSkinData, UnitArtKind, UnitRenderLibrary, UnitSkeleton};
use anyhow::{Context, Result, ensure};
use bevy::prelude::*;
use bevy::render::mesh::{
    Indices, PrimitiveTopology, VertexAttributeValues, skinning::SkinnedMeshInverseBindposes,
};
use std::collections::HashMap;

pub struct Infantry {
    pub uniform: bool,
    pub mesh: Handle<Mesh>,
    pub material: Handle<StandardMaterial>,
    pub skins: HashMap<UnitArtKind, SubmeshSkinData>,
}

pub struct Source {
    uniform: bool,
    mesh: Mesh,
    texture: Option<Image>,
    bones: Vec<(String, Mat4)>,
}

pub fn decode(data: &[u8]) -> Result<Source> {
    let file = gltf::Gltf::from_slice(data)?;
    ensure!(
        file.buffers().len() == 1
            && matches!(
                file.buffers().next().unwrap().source(),
                gltf::buffer::Source::Bin
            )
            && file
                .nodes()
                .filter(|n| n.mesh().is_some() && n.skin().is_some())
                .count()
                == 1
            && file.skins().len() == 1
            && file.meshes().len() == 1
            && file.nodes().len() <= 128,
        "expected a single embedded skin"
    );
    let blob = file.blob.as_deref().context("missing binary block")?;
    let skin = file.skins().next().unwrap();
    ensure!(
        (2..=96).contains(&skin.joints().len()),
        "rig exceeds joint budget"
    );
    let matrices = skin
        .reader(|_| Some(blob))
        .read_inverse_bind_matrices()
        .context("missing inverse bind matrices")?;
    ensure!(
        matrices.len() == skin.joints().len(),
        "incomplete bind pose"
    );
    let mut bones = Vec::new();
    for (joint, raw) in skin.joints().zip(matrices) {
        let key = joint
            .name()
            .context("name every joint")?
            .to_ascii_lowercase();
        let m = Mat4::from_cols_array_2d(&raw);
        ensure!(
            m.is_finite() && m.inverse().is_finite() && m.w_axis.truncate().length() < 4.0,
            "invalid bind pose"
        );
        ensure!(
            !key.trim().is_empty() && !bones.iter().any(|(k, _)| k == &key),
            "duplicate joint"
        );
        bones.push((key, m));
    }
    let mesh = file.meshes().next().unwrap();
    ensure!(mesh.primitives().len() == 1, "expected one primitive");
    let p = mesh.primitives().next().unwrap();
    ensure!(
        p.mode() == gltf::mesh::Mode::Triangles,
        "expected triangles"
    );
    let read = p.reader(|_| Some(blob));
    let pos = read.read_positions().context("positions")?;
    let n = pos.len();
    let normal = read.read_normals().context("normals")?;
    let pbr = p.material().pbr_metallic_roughness();
    let base = pbr.base_color_texture();
    ensure!(
        file.images().len() == usize::from(base.is_some()),
        "expected at most one referenced image"
    );
    let colors = read.read_colors(0).map(|c| c.into_rgba_f32());
    ensure!(
        colors.is_some() || base.is_some(),
        "expected COLOR_0 or a base colour texture"
    );
    let weights = read.read_weights(0).context("WEIGHTS_0")?.into_f32();
    let joints = read.read_joints(0).context("JOINTS_0")?.into_u16();
    ensure!(
        (3..=60000).contains(&n)
            && [
                normal.len(),
                colors.as_ref().map_or(n, |c| c.len()),
                weights.len(),
                joints.len()
            ]
            .iter()
            .all(|&k| k == n),
        "invalid vertex count"
    );
    let idx = read.read_indices().context("indices")?.into_u32();
    ensure!(
        (3..=240000).contains(&idx.len()) && idx.len().is_multiple_of(3),
        "bad index count"
    );
    let idx: Vec<_> = idx.collect();
    let pos: Vec<_> = pos.collect();
    let normal: Vec<_> = normal.collect();
    let mut colors: Vec<_> = colors.map_or_else(|| vec![[1.0; 4]; n], Iterator::collect);
    for color in &mut colors {
        for (channel, factor) in color.iter_mut().zip(pbr.base_color_factor()) {
            *channel *= factor;
        }
    }
    let weights: Vec<_> = weights.collect();
    let joints: Vec<_> = joints.collect();
    ensure!(
        idx.iter().all(|&i| (i as usize) < n)
            && pos.iter().flatten().all(|v| v.abs() < 4.0)
            && normal.iter().flatten().all(|v| v.is_finite())
            && colors.iter().flatten().all(|v| (0.0..=1.0).contains(v))
            && joints.iter().flatten().all(|&j| (j as usize) < bones.len())
            && weights
                .iter()
                .all(|w| w.iter().all(|&v| v >= 0.0) && (w.iter().sum::<f32>() - 1.0).abs() < 0.01),
        "invalid skin attributes"
    );
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normal)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_JOINT_INDEX,
            VertexAttributeValues::Uint16x4(joints),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, weights)
        .with_inserted_indices(Indices::U32(idx));
    let texture = if let Some(info) = base {
        ensure!(info.tex_coord() == 0, "expected UV set 0");
        let uv = read
            .read_tex_coords(0)
            .context("missing TEXCOORD_0")?
            .into_f32();
        ensure!(uv.len() == n, "UV count mismatch");
        let uv: Vec<_> = uv.collect();
        ensure!(uv.iter().flatten().all(|t| t.is_finite()), "invalid UV");
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
        Some(crate::mod_media::embedded_texture(
            info.texture().source().source(),
            blob,
        )?)
    } else {
        None
    };
    Ok(Source {
        texture,
        uniform: skin.name() == Some("POZ2_uniform"),
        mesh,
        bones,
    })
}

fn bind(
    src: &Source,
    target: &UnitSkeleton,
    poses: &mut Assets<SkinnedMeshInverseBindposes>,
) -> Option<SubmeshSkinData> {
    let mut indices = Vec::new();
    let mut matrices = Vec::new();
    for (name, inverse) in &src.bones {
        let i = target.bone_keys.iter().position(|n| n == name)?;
        let mut rest = Mat4::IDENTITY;
        let mut j = i;
        for _ in 0..target.bones.len() {
            let b = target.bones.get(j)?;
            rest = Mat4::from_rotation_translation(
                Quat::from_array(b.local_rot).normalize(),
                Vec3::from_array(b.local_pos),
            ) * rest;
            if b.parent < 0 {
                break;
            }
            j = b.parent as usize;
        }
        // Keep the artist's offsets in model axes, rotating them with the
        // animated bone. Remove the target skeleton's rest rotation first.
        let rotation = Mat4::from_quat(rest.to_scale_rotation_translation().1.inverse());
        indices.push(Some(i));
        matrices.push(rotation * *inverse);
    }
    Some(SubmeshSkinData {
        palette_to_skel: indices,
        inverse_bindposes: poses.add(SkinnedMeshInverseBindposes::from(matrices)),
    })
}

pub fn upload(
    src: Source,
    lib: Option<&UnitRenderLibrary>,
    meshes: &mut Assets<Mesh>,
    mats: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    poses: &mut Assets<SkinnedMeshInverseBindposes>,
) -> Infantry {
    let skins = lib
        .into_iter()
        .flat_map(|lib| lib.skeletons.iter())
        .filter_map(|(kind, skel)| Some((*kind, bind(&src, skel, poses)?)))
        .collect();
    Infantry {
        uniform: src.uniform,
        mesh: meshes.add(src.mesh),
        material: mats.add(StandardMaterial {
            base_color_texture: src.texture.map(|image| images.add(image)),
            perceptual_roughness: 0.91,
            cull_mode: None,
            double_sided: true,
            ..default()
        }),
        skins,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incompatible_sockets_fall_back_without_allocating_poses() {
        let src = Source {
            uniform: false,
            texture: None,
            mesh: Mesh::new(PrimitiveTopology::TriangleList, default()),
            bones: vec![("unmatched".into(), Mat4::IDENTITY)],
        };
        let skel = UnitSkeleton {
            bones: vec![],
            bone_keys: vec![],
            rifle_bone_index: None,
        };
        let mut assets = Assets::default();
        assert!(bind(&src, &skel, &mut assets).is_none());
        assert!(assets.is_empty());
    }

    #[test]
    fn malformed_rigs_are_rejected() {
        for bytes in [b"glTF".as_slice(), br#"{"asset":{"version":"2.0"}}"#] {
            assert!(decode(bytes).is_err());
        }
    }
}
