// Heavy carryable stone block: acts as a solid stepping stone that enemies turn around at,
// and crushes enemies caught in a short, heavy throw.
// States: 0 = resting, 1 = thrown, 2 = carried.

const REST = 0;
const THROWN = 1;
const CARRIED = 2;

const THROW_VX = 360;    // short heavy forward lob speed (~1.4 px/frame)
const THROW_VY = 460;    // small upward hop on forward throw (~1.8 px/frame)
const TOSS_VY = 1280;    // heavy upward heave (~5.0 px/frame, ~2 tiles)
const SLIDE_DECEL = 52;  // high ground friction for a heavy stone block
const DROP_LOCK = 4;     // brief cooldown before re-grabbing right after release

fn on_spawn(e) {
    e.set_var("state", global::REST);
    e.set_var("drop_lock", 0);
}

fn on_tick(e) {
    let drop_lock = e.get_var("drop_lock");
    if drop_lock > 0 {
        e.set_var("drop_lock", drop_lock - 1);
    }

    let state = e.get_var("state");
    if state == global::CARRIED {
        return;
    }

    if e.on_ground {
        let vx = e.vx;
        if vx > 0 {
            vx -= global::SLIDE_DECEL;
            if vx < 0 {
                vx = 0;
            }
            e.set_vx(vx);
        } else if vx < 0 {
            vx += global::SLIDE_DECEL;
            if vx > 0 {
                vx = 0;
            }
            e.set_vx(vx);
        }
        if vx == 0 {
            if state == global::THROWN {
                e.set_var("state", global::REST);
            }
            e.set_collect_coins(false);
        }
    }
}

fn on_touch(e) {
    if e.get_var("drop_lock") > 0 {
        return;
    }
    let state = e.get_var("state");
    if state == global::CARRIED {
        return;
    }
    let facing_toward = (e.player_facing > 0 && e.player_x <= e.center_x)
        || (e.player_facing < 0 && e.player_x >= e.center_x);
    if e.player_run && !e.player_carrying && facing_toward {
        e.set_var("state", global::CARRIED);
        e.set_var("drop_lock", 0);
        e.set_vx(0);
        e.set_vy(0);
        e.carry();
    }
}

fn on_release(e) {
    if e.player_down {
        e.set_var("state", global::REST);
        e.set_var("drop_lock", global::DROP_LOCK);
        e.set_vx(e.player_vx / 4);
        e.set_vy(0);
        e.set_collect_coins(true);
    } else if e.player_up {
        e.set_var("state", global::THROWN);
        e.set_var("drop_lock", global::DROP_LOCK);
        e.set_vx(e.player_vx / 3);
        e.set_vy(-global::TOSS_VY);
        e.set_collect_coins(true);
    } else {
        let dir = if e.player_facing < 0 { -1 } else { 1 };
        let boost = (dir * e.player_vx) / 3;
        let speed = global::THROW_VX + if boost > 0 { boost } else { 0 };
        e.set_var("state", global::THROWN);
        e.set_var("drop_lock", global::DROP_LOCK);
        e.set_vx(dir * speed);
        e.set_vy(-global::THROW_VY);
        e.set_collect_coins(true);
    }
}

fn on_collide(e, other) {
    if !other.harmful {
        return;
    }
    let state = e.get_var("state");
    if state == global::THROWN || (!e.on_ground && state != global::CARRIED) {
        e.remove_other();
    }
}
