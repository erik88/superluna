// Shudder-then-drop falling platform (wooden/timber): pauses and shakes briefly when stepped on
// before dropping briskly, and stays gone once it falls past the bottom of the level.
// States: 0 = idle, 1 = shuddering, 2 = falling.
// Optional per-instance vars: "shudder_frames", "accel" (sub-px/f^2), "max_fall" (sub-px/f).

const IDLE = 0;
const SHUDDER = 1;
const FALLING = 2;

const SHUDDER_FRAMES = 24; // 0.40 s warning shake before dropping
const FALL_ACCEL = 48;     // sub-pixels/frame^2 (~0.188 px/f^2)
const MAX_FALL = 1024;     // sub-pixels/frame (4.00 px/f)

fn on_spawn(e) {
    e.set_var("state", global::IDLE);
    e.set_var("timer", 0);
}

fn on_tick(e) {
    let state = e.get_var("state");
    if state == global::IDLE {
        if e.player_standing {
            let dur = e.get_var("shudder_frames");
            if dur <= 0 {
                dur = global::SHUDDER_FRAMES;
            }
            e.set_var("state", global::SHUDDER);
            e.set_var("timer", dur);
        }
        e.set_vx(0);
        e.set_vy(0);
    } else if state == global::SHUDDER {
        let timer = e.get_var("timer") - 1;
        if timer <= 0 {
            let accel = e.get_var("accel");
            if accel <= 0 {
                accel = global::FALL_ACCEL;
            }
            e.set_var("state", global::FALLING);
            e.set_var("timer", 0);
            e.set_vx(0);
            e.set_vy(accel);
        } else {
            e.set_var("timer", timer);
            e.set_vx(0);
            e.set_vy(0);
        }
    } else {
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
    }
}
