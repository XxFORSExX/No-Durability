//! No durability: items never lose durability, and damaged items get repaired.
//!
//! - `ITEM_DAMAGE` is cancelled, so tools, weapons and armour never wear out.
//! - A timer repairs every damaged item in the inventory (hotbar, main inventory, armour,
//!   off hand and optionally the ender chest) of every online player.

use soulshale_plugin::prelude::*;
use soulshale_plugin::scheduler;
use soulshale_plugin::{Config, ItemStack};

const TICKS_PER_SECOND: u64 = 20;

/// Slots of a player that can hold a damaged item.
fn player_slots(ender_chest: bool) -> Vec<String> {
    let mut slots: Vec<String> = Vec::with_capacity(9 + 27 + 4 + 1 + 27);
    slots.extend((0..9).map(|i| format!("hotbar.{i}")));
    slots.extend((0..27).map(|i| format!("inventory.{i}")));
    slots.extend(
        ["armor.head", "armor.chest", "armor.legs", "armor.feet", "weapon.offhand"]
            .iter()
            .map(|s| (*s).to_owned()),
    );
    if ender_chest {
        slots.extend((0..27).map(|i| format!("enderchest.{i}")));
    }
    slots
}

/// Whether a stack has a damage value above 0.
fn is_damaged(stack: &ItemStack) -> bool {
    match stack.component("minecraft:damage") {
        Ok(snbt) => {
            let digits: String = snbt
                .trim()
                .trim_start_matches('+')
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '-')
                .collect();
            digits.parse::<i64>().map(|v| v > 0).unwrap_or(false)
        }
        Err(_) => false,
    }
}

fn repair_player(ctx: &Ctx<'_>, uuid: Uuid, slots: &[String]) -> Result<()> {
    let entity = ctx.player(uuid).entity();
    for name in slots {
        // A slot the player lacks or an unreadable slot is skipped.
        let Ok(stack) = entity.slot(name) else {
            continue;
        };
        if stack.is_empty() || !is_damaged(&stack) {
            continue;
        }
        if stack.set_component("minecraft:damage", "0").is_ok() {
            let _ = entity.set_slot(name, &stack);
        }
    }
    Ok(())
}

struct NoDurability;

impl Plugin for NoDurability {
    fn load(load: &mut Load<Self>) -> Result<Self> {
        let config: Config = load.config(include_str!("../config.toml"))?;
        let seconds = config
            .int("repair-interval")
            .ok()
            .filter(|v| (1..=3600).contains(v))
            .map(|v| v.unsigned_abs())
            .unwrap_or(1);
        let ender_chest = config.bool_or("repair-ender-chest", true);

        // 1. Items never lose durability.
        load.on::<event::ItemDamage>().handle(|_, _ctx, e| {
            e.cancel();
            Ok(())
        })?;

        // 2. Damaged items get repaired, on a timer.
        let slots = std::sync::Arc::new(player_slots(ender_chest));
        scheduler::every(
            Owner::Global,
            TICKS_PER_SECOND,
            seconds * TICKS_PER_SECOND,
            move |_ctx| {
                for player in Player::online()? {
                    let uuid = player.uuid();
                    let slots = std::sync::Arc::clone(&slots);
                    if let Ok(owner) = scheduler::owner_of_entity(uuid) {
                        let _ = scheduler::run_on(owner, 0, move |ctx| {
                            repair_player(ctx, uuid, &slots)
                        });
                    }
                }
                Ok(())
            },
        )?;
        Ok(NoDurability)
    }
}

soulshale_plugin::export_plugin!(NoDurability);
