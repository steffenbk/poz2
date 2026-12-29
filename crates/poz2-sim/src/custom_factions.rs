//! Custom factions: armies a native mod pack adds beside the five retail ones.
//!
//! [`Faction`] stays a closed enum. A custom faction names one of the five as its
//! `base_faction`, and everything keyed by the enum (tech tree, buildings, HUD art, AI) uses
//! that army; the custom faction adds its own roster, starting squads and commander pool on
//! top. [`CustomFactionRegistry`] lives in [`crate::mod_overrides::ModState`], beside the
//! stats the roster names, so it travels with a match and its snapshots.
//!
//! A registry entry only holds ids that resolved when the pack was applied
//! ([`crate::ArmyStatsDb::apply_mod_packs`]).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::construction::construction_markers::building_marker_ebp;
use crate::stats::UnitBlueprintStats;
use crate::{ArmyStatsDb, BuildingKind, Faction, PlayerId, SimWorld, SquadId};

/// Which alliance a custom faction fights for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FactionSide {
    Allies,
    Axis,
}

/// `[factions.<id>]` as an override file writes it, before its ids are resolved.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CustomFactionSpec {
    pub display_name: String,
    #[serde(default)]
    pub description: String,
    pub side: FactionSide,
    /// `soviet`, `german`, `aef`, `west_german` or `british` ([`Faction::code`]).
    pub base_faction: String,
    /// Defaults to the base faction's own headquarters.
    pub starting_hq: Option<String>,
    pub starting_engineer: String,
    pub roster: Vec<RosterSpec>,
    #[serde(default)]
    pub commanders: Vec<CustomCommanderDef>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RosterSpec {
    pub squad: String,
    pub building: String,
}

/// One squad a custom faction trains.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomRosterEntry {
    /// Squad blueprint id: a retail squad, or one a mod pack added.
    pub squad: String,
    /// Building of the base faction that trains it.
    pub building: BuildingKind,
}

/// One commander of a custom faction's pool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CustomCommanderDef {
    pub id: String,
    pub display_name: String,
    #[serde(default)]
    pub description: String,
    /// Keys of [`ArmyStatsDb::doctrine_abilities`] once registered, in slot order.
    pub abilities: Vec<String>,
}

/// A registered custom faction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomFactionDef {
    pub id: String,
    pub display_name: String,
    pub description: String,
    pub side: FactionSide,
    /// Army whose tech tree, buildings and art stand in for this one, and the [`Faction`] a
    /// player of this faction is seated with.
    pub base_faction: Faction,
    /// Entity blueprint of the headquarters the player starts with.
    pub starting_hq: String,
    /// Squad blueprint of the engineers the player starts with.
    pub starting_engineer: String,
    pub roster: Vec<CustomRosterEntry>,
    /// Compacted simulation seats. Keep this within each custom entry so the
    /// snapshot layout of a match without custom factions remains unchanged.
    #[serde(default)]
    pub(crate) seats: BTreeSet<PlayerId>,
    /// Empty when the faction uses its base faction's commanders.
    pub commanders: Vec<CustomCommanderDef>,
}

/// Most ability slots a commander has, as in retail.
pub const COMMANDER_SLOTS: usize = 5;

/// Every custom faction of a match, by id.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CustomFactionRegistry {
    factions: BTreeMap<String, CustomFactionDef>,
}

impl CustomFactionRegistry {
    pub fn get(&self, id: &str) -> Option<&CustomFactionDef> {
        self.factions.get(id)
    }

    /// Custom factions in id order.
    pub fn iter(&self) -> impl Iterator<Item = &CustomFactionDef> {
        self.factions.values()
    }

    pub fn len(&self) -> usize {
        self.factions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.factions.is_empty()
    }

    /// Add `def`. Refuses an id another custom faction or a retail army has.
    pub(crate) fn register(&mut self, def: CustomFactionDef) -> Result<(), String> {
        if Faction::from_code(&def.id).is_some() {
            return Err(format!("'{}' is one of the five retail armies", def.id));
        }
        if self.factions.contains_key(&def.id) {
            return Err(format!("faction '{}' is already registered", def.id));
        }
        self.factions.insert(def.id.clone(), def);
        Ok(())
    }
}

/// Entity blueprint of `faction`'s headquarters.
pub(crate) fn hq_blueprint(faction: Faction) -> &'static str {
    building_marker_ebp(faction, BuildingKind::Hq).expect("every army has a headquarters")
}

/// The building an override file's `building` names.
pub(crate) fn building_from_code(code: &str) -> Option<BuildingKind> {
    Some(match code {
        "hq" => BuildingKind::Hq,
        "barracks" => BuildingKind::Barracks,
        "support_depot" => BuildingKind::SupportDepot,
        "motor_pool" => BuildingKind::MotorPool,
        "tank_depot" => BuildingKind::TankDepot,
        _ => return None,
    })
}

impl ArmyStatsDb {
    /// Select a pack's roster before creating a skirmish. Only new blueprints can
    /// enter this queue. Base commander cards cannot dispatch extra squads.
    pub fn select_custom_faction(&mut self, player: PlayerId, id: &str) -> Result<(), String> {
        let def = self.custom_faction(id).ok_or_else(|| format!("Unknown faction {id}"))?;
        if def.roster.is_empty()
            || !self.mods.added_squads.contains_key(&def.starting_engineer)
            || def.roster.iter().any(|e| !self.mods.added_squads.contains_key(&e.squad))
        {
            return Err(format!("{id} needs a custom starter and training roster"));
        }
        for army in self.mods.custom_factions.factions.values_mut() {
            if army.id == id {
                army.seats.insert(player);
            } else {
                army.seats.remove(&player);
            }
        }
        Ok(())
    }

    pub fn custom_faction(&self, id: &str) -> Option<&CustomFactionDef> {
        self.mods.custom_factions.get(id)
    }

    /// What custom faction `id` trains, in the order its mod lists it. Empty for an unknown
    /// faction.
    pub fn custom_roster(&self, id: &str) -> Vec<(&CustomRosterEntry, UnitBlueprintStats)> {
        self.custom_faction(id)
            .into_iter()
            .flat_map(|def| &def.roster)
            .filter_map(|entry| Some((entry, self.squad_blueprint(&entry.squad)?)))
            .collect()
    }
}

impl SimWorld {
    pub fn player_custom_faction(&self, player: PlayerId) -> Option<&CustomFactionDef> {
        let base = self.players.get(player as usize)?.faction;
        self.stats.mods.custom_factions.iter()
            .find(|def| def.base_faction == base && def.seats.contains(&player))
    }

    /// A custom seat borrows the base tech tree, but only its own roster supplies troops.
    /// Relief cards grant a replacement after losses instead of dispatching immediately.
    pub(crate) fn excludes_base_dispatch(&self, player: PlayerId, row: &crate::DoctrineAbility) -> bool {
        self.player_custom_faction(player).is_some()
            && (matches!(row.effect(), crate::DoctrineEffect::CallIn { .. })
                || matches!(row.key(), "relief_infantry" | "rapid_conscription"))
    }

    // Legacy commands bypass doctrine slots and also have dedicated Soviet handlers.
    pub(crate) fn excludes_legacy_dispatch(
        &self,
        player: PlayerId,
        ability: crate::CommanderAbilityKind,
    ) -> bool {
        use crate::CommanderAbilityKind as Kind;
        use crate::protocol::AbilityResolution as Resolution;
        self.player_custom_faction(player).is_some()
            && match ability.resolution() {
                Some(resolution) => matches!(
                    resolution,
                    Resolution::HeavyTank | Resolution::MediumVehicle
                        | Resolution::EliteInfantry | Resolution::TeamWeapon
                ),
                None => matches!(
                    ability,
                    Kind::CallInGuards | Kind::HeavyMortarBarrage | Kind::CallInShocks
                        | Kind::CallInKv8 | Kind::CallInKv1 | Kind::CallInT3485 | Kind::CallInIs2
                ),
            }
    }

    pub(crate) fn custom_engineer(&self, player: PlayerId) -> Option<UnitBlueprintStats> {
        let id = &self.player_custom_faction(player)?.starting_engineer;
        self.stats.squad_blueprint(id)
    }

    /// Field squad blueprint `squad`, a modded one included, for `player_id` at its
    /// headquarters: free of charge, but within the population cap. For match set-up and
    /// tools. It changes the world directly, so in a lockstep match every peer must call it
    /// on the same tick.
    pub fn spawn_squad_by_id(&mut self, player_id: PlayerId, squad: &str) -> Option<SquadId> {
        let bp = self.stats.squad_blueprint(squad)?;
        self.spawn_blueprint(player_id, bp)
    }
}
