//! Opt-in, timed local skirmish smoke test for mod authors.
use super::*;

#[derive(Resource)]
struct Tour {
    dir: PathBuf,
    started: Option<f64>,
    next: u32,
    warmup: usize,
}

pub fn tour(app: &mut App, dir: PathBuf) -> Result<()> {
    std::fs::create_dir_all(&dir)?;
    anyhow::ensure!(
        !(0..19).any(|i| dir.join(format!("army-{i:02}.png")).exists()),
        "Choose a fresh preview capture directory"
    );
    let mut options = app.world_mut().resource_mut::<GameOptions>();
    options.in_match_music = false;
    options.music_volume = 0.0;
    app.insert_resource(Tour {
        dir,
        started: None,
        next: 0,
        warmup: 0,
    })
    .add_systems(
        PostUpdate,
        frame.before(bevy::transform::TransformSystem::TransformPropagate),
    );
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn frame(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut tour: ResMut<Tour>,
    mut sim: ResMut<SimResource>,
    mut ctrl: ResMut<PlayerControlState>,
    mut camera: Query<(&mut RtsCamera, &mut Transform)>,
    mut sounds: EventWriter<GameSfx>,
    media: Res<mod_media::ArmyMedia>,
    mut exit: EventWriter<AppExit>,
) {
    let Ok((mut cam, mut tf)) = camera.get_single_mut() else {
        return;
    };
    tour.warmup += 1;
    if tour.warmup < 40 {
        return;
    }
    let now = time.elapsed_secs_f64();
    let t = (now - *tour.started.get_or_insert(now)) as f32;
    if t >= 95.0 {
        exit.send(AppExit::Success);
        return;
    }
    let Some(sq) = sim
        .world
        .squads
        .values()
        .find(|s| s.owner == 0 && !s.role.is_vehicle())
    else {
        return;
    };
    let (id, x, z) = (sq.id, sq.x, sq.z);
    let phase = (t / 5.0) as u32;
    let wide = phase.is_multiple_of(4);
    let (cx, cz) = if wide {
        sim.world
            .buildings
            .iter()
            .find(|b| b.owner == 0 && b.kind == BuildingKind::Hq)
            .map_or((x, z), |b| (b.x, b.z))
    } else {
        let (dx, dz) = sq.slot_offsets.first().copied().unwrap_or_default();
        (x + dx, z + dz)
    };
    cam.focus = Vec3::new(
        cx,
        sim.world.height_at(cx, cz) + if wide { 0.6 } else { 0.65 },
        cz,
    );
    cam.distance = if wide {
        21.0
    } else if phase % 4 == 2 {
        4.2
    } else {
        8.5
    };
    cam.pitch = if wide { 0.71 } else { 0.30 };
    cam.yaw = t * 0.16;
    *tf = cam.compute_transform();
    if phase < tour.next || t % 5.0 < 1.0 {
        return;
    }
    tour.next = phase + 1;
    input::select_only_squad(&mut ctrl, id);
    eprintln!(
        "Army preview {phase}: {} at {x:.2} {z:.2}, {} buildings, {} infantry",
        sq.retail_squad,
        media.buildings.len(),
        media.infantry.len()
    );
    if phase % 4 == 1 {
        let sign = if phase % 8 == 1 { 1.0 } else { -1.0 };
        sim.issue_player_commands(&[SimCommand::Move {
            squad_id: id,
            x: x - 9.0 * sign,
            z: z - 6.0 * sign,
            facing: None,
        }]);
    } else {
        sounds.send(GameSfx::UnitSelect {
            role: sq.role,
            name: sq.display_name.clone(),
            is_mortar: sq.weapon.is_mortar,
            retail_squad: audio::voice_stem(sq).to_owned(),
        });
    }
    let path = tour.dir.join(format!("army-{phase:02}.png"));
    commands.spawn(Screenshot::primary_window()).observe(
        move |trigger: Trigger<ScreenshotCaptured>| {
            if let Err(e) = write_screenshot_png(&trigger.event().0, &path) {
                warn!("Army preview: {e}");
            }
        },
    );
}
