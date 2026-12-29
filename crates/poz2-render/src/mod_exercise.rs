//! Optional local QA scenario. Uses ordinary build, research, production and battle orders.
use super::*;
use poz2_sim::protocol::building_required_tech;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Resource, Default)]
pub struct Exercise {
    dir: PathBuf,
    start: Option<f64>,
    next_order: u64,
    next_attack: u64,
    produced: BTreeSet<String>,
    completed: BTreeSet<String>,
    observed: BTreeMap<SquadId, String>,
    shots: BTreeMap<String, usize>,
    hits: usize,
    fighting: Option<SquadId>,
    targets: VecDeque<Subject>,
    current: Option<Subject>,
    next_shot: f64,
    number: usize,
    combat_frames: usize,
    last_combat: u64,
    late_shots: usize,
    finished: bool,
    warmup: usize,
}

#[derive(Clone, Copy)]
enum Subject {
    Building(u32),
    Soldier(SquadId),
    Combat(SquadId),
}

pub fn install(app: &mut App, dir: PathBuf) -> Result<()> {
    std::fs::create_dir_all(&dir)?;
    anyhow::ensure!(
        std::fs::read_dir(&dir)?.next().is_none(),
        "Use an empty directory for army exercise captures"
    );
    let mut options = app.world_mut().resource_mut::<GameOptions>();
    options.in_match_music = false;
    options.music_volume = 0.0;
    app.insert_resource(Exercise { dir, ..default() })
        .add_systems(
            PostUpdate,
            frame.before(bevy::transform::TransformSystem::TransformPropagate),
        );
    Ok(())
}

const TIERS: [BuildingKind; 4] = [
    BuildingKind::Barracks,
    BuildingKind::SupportDepot,
    BuildingKind::MotorPool,
    BuildingKind::TankDepot,
];

impl Exercise {
    pub fn observe(&mut self, w: &SimWorld) {
        if self.finished {
            return;
        }
        for b in w
            .buildings
            .iter()
            .filter(|b| b.owner == 0 && b.kind != BuildingKind::BaseBunker && b.is_complete())
        {
            if self.completed.insert(format!("{:?}", b.kind)) {
                eprintln!("QA t={} completed {:?}", w.tick, b.kind);
                self.targets.push_back(Subject::Building(b.id));
            }
        }
        for s in w.squads.values().filter(|s| s.owner == 0) {
            if let std::collections::btree_map::Entry::Vacant(e) = self.observed.entry(s.id) {
                e.insert(s.retail_squad.clone());
                if self.produced.insert(s.retail_squad.clone()) {
                    eprintln!("QA t={} deployed {} id={}", w.tick, s.retail_squad, s.id);
                    self.targets.push_back(Subject::Soldier(s.id));
                }
            }
        }
        for shot in &w.last_shots {
            let Some(id) = shot.shooter_id else { continue };
            let Some(key) = self.observed.get(&id) else {
                continue;
            };
            if !self.shots.contains_key(key) {
                eprintln!("QA t={} firing {key}", w.tick);
            }
            *self.shots.entry(key.clone()).or_default() += 1;
            self.hits += usize::from(shot.hit);
            if self.completed.len() == 5 {
                self.late_shots += 1;
                if w.tick >= self.last_combat + 96 && self.combat_frames < 14 {
                    self.fighting = Some(id);
                    self.last_combat = w.tick;
                }
            }
        }
    }

    fn orders(&mut self, w: &mut SimWorld) {
        let Some(army) = w.player_custom_faction(0) else {
            return;
        };
        let roster: Vec<_> = army
            .roster
            .iter()
            .map(|e| (e.squad.clone(), e.building))
            .collect();
        let starter = army.starting_engineer.clone();
        let faction = w.players[0].faction;
        for kind in TIERS {
            if let Some(tech) = building_required_tech(faction, kind)
                && w.can_research_faction_tech(0, tech)
            {
                w.apply_commands(0, &[SimCommand::ResearchFactionTech { tech }]);
                eprintln!("QA t={} research {tech:?}", w.tick);
                break;
            }
        }
        for kind in TIERS {
            if w.has_building(0, kind) {
                continue;
            }
            if let Some(b) = w.buildings.iter().find(|b| b.owner == 0 && b.kind == kind) {
                let building_id = b.id;
                let assign:Vec<_>=w.squads.values().filter(|s|s.owner==0 && s.retail_squad==starter
                    && !matches!(s.order,poz2_sim::OrderKind::ConstructBuilding(id) if id==building_id))
                    .map(|s|SimCommand::ConstructBuilding{squad_id:s.id,building_id}).collect();
                w.apply_commands(0, &assign);
            } else if w.building_unlocked(0, kind)
                && let Some((x, z)) = w.base_structure_site(0, kind)
            {
                w.apply_commands(0, &[SimCommand::BuildStructure { kind, x, z }]);
                eprintln!("QA t={} placed {kind:?} at {x:.1} {z:.1}", w.tick);
            }
            break;
        }
        for (key, kind) in &roster {
            let needs_builder = *key == starter
                && self.completed.len() < 5
                && !w
                    .squads
                    .values()
                    .any(|s| s.owner == 0 && s.retail_squad == starter);
            let replace = self.completed.len() == 5
                && !self.shots.contains_key(key)
                && !w
                    .squads
                    .values()
                    .any(|s| s.owner == 0 && &s.retail_squad == key);
            if (!needs_builder && !replace && self.produced.contains(key))
                || !w.has_building(0, *kind)
            {
                continue;
            }
            if w.buildings
                .iter()
                .filter(|b| b.owner == 0)
                .flat_map(|b| &b.production_queue)
                .any(|q| q.retail_sbps.as_ref() == Some(key))
            {
                continue;
            }
            w.apply_commands(0, &[SimCommand::ProduceRetail { sbps: key.clone() }]);
        }
        if w.tick < self.next_attack {
            return;
        }
        self.next_attack = w.tick + 160;
        let enemy = &w.players[1];
        let (x, z) = (enemy.hq_x, enemy.hq_z);
        let objectives: Vec<_> = w
            .points
            .iter()
            .filter(|p| p.kind == poz2_sim::PointKind::Victory && p.owner_team != Some(0))
            .collect();
        let mut orders = vec![];
        let mut cap = 0;
        let ready = roster.iter().all(|(k, _)| self.produced.contains(k));
        for s in w.squads.values().filter(|s| s.owner == 0 && !s.retreating) {
            let squad_id = s.id;
            if s.retail_squad == starter && self.completed.len() < 5 {
                continue;
            }
            let order = if !s.role.is_vehicle()
                && !s.weapon.is_mortar
                && s.models > 1
                && cap < objectives.len()
            {
                cap += 1;
                SimCommand::Capture {
                    squad_id,
                    point_id: objectives[cap - 1].id,
                }
            } else if !ready {
                if s.role.is_vehicle() || objectives.is_empty() {
                    continue;
                }
                SimCommand::AttackMove {
                    squad_id,
                    x: objectives[0].x,
                    z: objectives[0].z,
                }
            } else if let Some(spec) = poz2_sim::barrage_spec(faction, s) {
                let target = w
                    .squads
                    .values()
                    .filter(|t| t.team != s.team && w.is_squad_visible_to_team(t.id, s.team))
                    .min_by(|a, b| {
                        ((a.x - s.x).hypot(a.z - s.z)).total_cmp(&(b.x - s.x).hypot(b.z - s.z))
                    });
                let (x, z) = target.map_or((x, z), |t| (t.x, t.z));
                if (x - s.x).hypot(z - s.z) <= spec.range {
                    SimCommand::Barrage { squad_id, x, z }
                } else {
                    SimCommand::AttackMove { squad_id, x, z }
                }
            } else if (s.x - x).hypot(s.z - z) < 35.0
                && let Some(b) = w
                    .buildings
                    .iter()
                    .find(|b| b.owner == 1 && b.kind == BuildingKind::Hq && b.hp > 0.0)
            {
                SimCommand::AttackBuilding {
                    squad_id,
                    building_id: b.id,
                }
            } else {
                SimCommand::AttackMove { squad_id, x, z }
            };
            orders.push(order);
        }
        w.apply_commands(0, &orders);
        eprintln!(
            "QA t={} vp={:?} roster={} structures={} hits={} late={} losses={}/{}",
            w.tick,
            w.team_vp,
            self.produced.len(),
            self.completed.len(),
            self.hits,
            self.late_shots,
            w.players[0].squads_lost,
            w.players[1].squads_lost
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn frame(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut test: ResMut<Exercise>,
    mut sim: ResMut<SimResource>,
    mut ctrl: ResMut<PlayerControlState>,
    mut camera: Query<(&mut RtsCamera, &mut Transform)>,
    mut exit: EventWriter<AppExit>,
    media: Res<mod_media::ArmyMedia>,
) {
    let Ok((mut cam, mut tf)) = camera.get_single_mut() else {
        return;
    };
    if test.finished {
        return;
    }
    test.warmup += 1;
    if test.warmup < 40 {
        return;
    }
    let now = time.elapsed_secs_f64();
    if test.start.is_none() {
        test.start = Some(now);
        test.next_shot = now + 1.2;
        test.next_attack = 240;
        sim.speed_mult = 6.;
        ctrl.human_playing_team0 = true;
        for p in &mut sim.world.players {
            p.resources.manpower += 10000.;
            p.resources.fuel += 4000.;
            p.resources.munitions += 3000.;
            p.popcap_max = 400;
        }
        eprintln!(
            "QA loaded models={} buildings={} rigs={}",
            media.models.len(),
            media.buildings.len(),
            media.infantry.len()
        );
        test.observe(&sim.world);
    }
    let elapsed = now - test.start.unwrap();
    let tick = sim.world.tick;
    if sim.world.winner_team.is_some() || tick >= 14400 || elapsed > 480. {
        test.finished = true;
        eprintln!(
            "QA result tick={tick} winner={:?} roster={:?} buildings={:?} shots={:?} hits={} late={} frames={}",
            sim.world.winner_team,
            test.produced,
            test.completed,
            test.shots,
            test.hits,
            test.late_shots,
            test.number
        );
        exit.send(AppExit::Success);
        return;
    }
    if tick >= test.next_order {
        test.next_order = tick + 16;
        test.orders(&mut sim.world);
    }
    if test.current.is_none() {
        test.current = test
            .targets
            .pop_front()
            .or_else(|| test.fighting.take().map(Subject::Combat));
        if test.current.is_some() {
            test.next_shot = test.next_shot.max(now + 0.65);
        }
    }
    let Some(subject) = test.current else { return };
    let w = &sim.world;
    let (x, z, distance, tag) = match subject {
        Subject::Building(id) => {
            let Some(b) = w.buildings.iter().find(|b| b.id == id) else {
                test.current = None;
                return;
            };
            ctrl.selected.clear();
            ctrl.selected_building = Some(id);
            (b.x, b.z, 22., format!("{:?}", b.kind))
        }
        Subject::Soldier(id) | Subject::Combat(id) => {
            let Some(s) = w.squads.get(&id) else {
                test.current = None;
                return;
            };
            input::select_only_squad(&mut ctrl, id);
            if matches!(subject, Subject::Combat(_)) {
                (s.x, s.z, 40., format!("combat-{}", s.id))
            } else {
                (
                    s.x,
                    s.z,
                    if s.role.is_vehicle() { 15. } else { 11. },
                    format!("squad-{}", s.id),
                )
            }
        }
    };
    cam.focus = Vec3::new(x, w.height_at(x, z) + 0.42, z);
    cam.distance = distance;
    cam.pitch = if distance > 25. { 0.88 } else { 0.86 };
    cam.yaw = 0.58 + elapsed as f32 * 0.11;
    *tf = cam.compute_transform();
    if now < test.next_shot {
        return;
    }
    test.number += 1;
    if matches!(subject, Subject::Combat(_)) {
        test.combat_frames += 1;
    }
    let path = test.dir.join(format!("{:02}-{tag}.png", test.number));
    test.current = None;
    test.next_shot = now + 1.25;
    commands.spawn(Screenshot::primary_window()).observe(
        move |trigger: Trigger<ScreenshotCaptured>| {
            if let Err(e) = write_screenshot_png(&trigger.event().0, &path) {
                warn!("Army exercise: {e}");
            }
        },
    );
}
