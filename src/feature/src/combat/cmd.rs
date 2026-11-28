// Config block: VK_SPACE=0x20; LEGIT_MIN_STEP=0.02; вся запись — только под MutationGuard.
use wallbang_core::math::{angle_diff, angle_to, QAngle};
use wallbang_core::mutation;
use wallbang_core::state::GameState;
use wallbang_core::usercmd::{UserCmd, IN_ATTACK};

const LEGIT_MIN_STEP: f32 = 0.02;

/// Published by the render callback so an idle CreateMove never reads command
/// memory or waits for settings locks on the simulation thread.
pub fn requires_command(settings: &wallbang_config::Settings) -> bool {
    let misc = &settings.misc;
    misc.allow_writes
        && (misc.bhop
            || misc.autostrafe
            || misc.movement.mini_jump
            || misc.movement.edgejump
            || misc.movement.jumpbug
            || settings.combat.ragebot.enabled
            || (settings.combat.legit.enabled && settings.combat.legit.group().aimbot))
}

#[cfg(test)]
mod command_gate_tests {
    use super::*;

    #[test]
    fn idle_command_path_stays_off_and_each_movement_feature_enables_it() {
        let mut settings = wallbang_config::Settings::default();
        settings.combat.ragebot.enabled = false;
        settings.combat.legit.enabled = false;
        settings.misc.bhop = false;
        settings.misc.autostrafe = false;
        settings.misc.movement.mini_jump = false;
        settings.misc.movement.edgejump = false;
        settings.misc.movement.jumpbug = false;
        settings.misc.allow_writes = true;
        assert!(!requires_command(&settings));
        for index in 0..5 {
            let mut enabled = settings.clone();
            match index {
                0 => enabled.misc.bhop = true,
                1 => enabled.misc.autostrafe = true,
                2 => enabled.misc.movement.mini_jump = true,
                3 => enabled.misc.movement.edgejump = true,
                _ => enabled.misc.movement.jumpbug = true,
            }
            assert!(requires_command(&enabled));
            enabled.misc.allow_writes = false;
            assert!(!requires_command(&enabled));
        }
        settings.combat.ragebot.enabled = true;
        assert!(requires_command(&settings));
    }
}

/// Вызывается из detour'а CCSGOInput::CreateMove (игровой поток).
pub fn on_create_move(cmd: UserCmd, state: &GameState) {
    let Some(settings) = state.try_settings() else {
        return;
    };
    let allowed = settings.misc.allow_writes;
    let rage_enabled = settings.combat.ragebot.enabled;
    let legit_enabled = settings.combat.legit.enabled && settings.combat.legit.group().aimbot;
    let smooth = settings.combat.legit.group().smooth;
    drop(settings);
    if cmd.base() == 0 || !allowed || !mutation::is_allowed() {
        return;
    }
    let Some(_guard) = mutation::acquire() else {
        return;
    };

    // Movement: порт Celerity (bhop/autostrafe/mini_jump/edgejump/jumpbug).
    crate::movement::on_create_move(cmd, state);

    if !rage_enabled && !legit_enabled {
        return;
    }

    let decision = super::run(state, cmd.client_tick().max(0) as u32);
    if !decision.fire || decision.target.is_none() {
        return;
    }
    let Some(from) = UserCmd::local_eye_position() else {
        return;
    };
    let want = angle_to(from, decision.point).normalized();

    if rage_enabled {
        // silent: углы живут только в команде, живой обзор не трогаем.
        cmd.set_view_angles(want);
        cmd.add_buttons(IN_ATTACK);
    } else {
        let current = cmd.view_angles().unwrap_or(want);
        let smooth = smooth as f32;
        let step = (1.0 - smooth / 100.0).clamp(LEGIT_MIN_STEP, 1.0);
        let next = QAngle::new(
            current.pitch + angle_diff(want.pitch, current.pitch) * step,
            current.yaw + angle_diff(want.yaw, current.yaw) * step,
            0.0,
        )
        .normalized();
        cmd.set_view_angles(next);
        super::silent::apply_angles(next);
        cmd.add_buttons(IN_ATTACK);
    }
}
