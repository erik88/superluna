// Immediate-drop falling platform (slate/stone): begins accelerating downward as soon as the
// player steps on it, and stays gone once it falls past the bottom of the level.
// States: 0 = idle, 1 = falling.
// Optional per-instance vars: "accel" (sub-px/f^2), "max_fall" (sub-px/f).

const IDLE = 0;
const FALLING = 1;

const FALL_ACCEL = 20;  // sub-pixels/frame^2 (~0.078 px/f^2)
const MAX_FALL = 768;   // sub-pixels/frame (3.00 px/f)

fn on_spawn(e) {
    e.set_var("state", global::IDLE);
}

fn on_tick(e) {
    let state = e.get_var("state");
    if state == global::IDLE && e.player_standing {
        state = global::FALLING;
        e.set_var("state", state);
    }

    if state == global::FALLING {
        let accel = e.get_var("accel");
        if accel <= 0 {
            accel = global::FALL_ACCEL;
        }
        let max_fall = e.get_var("max_fall");
        if max_fall <= 0 {
            max_fall = global::MAX_FALL;
        }
        let vy = e.vy + accel;
        if vy > max_fall {
            vy = max_fall;
        }
        e.set_vx(0);
        e.set_vy(vy);
    } else {
        e.set_vx(0);
        e.set_vy(0);
    }
}
