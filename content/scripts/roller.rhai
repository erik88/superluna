// Armored pillbug that curls into a kickable, carryable ball when stomped.
// States: 0 = walking, 1 = curled (still/sliding), 2 = rolling (kicked), 3 = carried.

const WALK = 0;
const CURLED = 1;
const ROLL = 2;
const CARRIED = 3;

const WALK_SPEED = 96;   // sub-pixels per frame (0.375 px)
const ROLL_SPEED = 736;  // base standing/ground kick speed (2.875 px/frame)
const TOSS_VY = 1840;    // upward toss launch speed (7.19 px/frame, ~134 px peak under 48 sub-px/f^2 gravity)
const SLIDE_DECEL = 34;  // ground friction deceleration for gentle put-down & toss landing (sub-px/f^2)
const WAKE_FRAMES = 300; // 5 seconds standing still before uncurling
const STOMP_GRACE = 8;   // frames after stomp so bounce-off overlap does not auto-kick
const KICK_GRACE = 15;   // frames after kick so the player clears the ball cleanly (even off nearby walls)
const KICK_STOMP_GRACE = 5; // frames after top-kicking a curled ball so non-bouncing fall does not re-stomp it
const TOSS_GRACE = 14;   // frames after upward toss so it clears the player cleanly
const DROP_LOCK = 4;     // frames to latch gentle-drop overlap until player separates

fn kick_dir(e) {
    if e.player_x < e.center_x {
        1
    } else if e.player_x > e.center_x {
        -1
    } else if e.player_vx < 0 {
        -1
    } else {
        1
    }
}

fn on_spawn(e) {
    e.set_var("state", global::WALK);
    e.set_var("dir", -1);
    e.set_var("roll_speed", global::ROLL_SPEED);
    e.set_var("timer", 0);
    e.set_var("grace", 0);
    e.set_var("stomp_grace", 0);
    e.set_var("drop_lock", 0);
}

fn on_tick(e) {
    let grace = e.get_var("grace");
    if grace > 0 {
        e.set_var("grace", grace - 1);
    }
    let stomp_grace = e.get_var("stomp_grace");
    if stomp_grace > 0 {
        e.set_var("stomp_grace", stomp_grace - 1);
    }
    let drop_lock = e.get_var("drop_lock");
    if drop_lock > 0 {
        e.set_var("drop_lock", drop_lock - 1);
    }

    let state = e.get_var("state");
    if state == global::CARRIED {
        return;
    }

    let dir = e.get_var("dir");
    if dir == 0 {
        dir = -1;
    }

    if state == global::WALK {
        if (dir < 0 && e.hit_wall_left) || (dir > 0 && e.hit_wall_right) {
            dir = -dir;
        } else if e.on_ground {
            // Probe the floor just past the leading foot.
            let probe_x = if dir < 0 { e.left - 1 } else { e.right + 1 };
            if !e.floor_at(probe_x, e.bottom + 1) {
                dir = -dir;
            }
        }
        e.set_var("dir", dir);
        e.set_vx(dir * global::WALK_SPEED);
    } else if state == global::CURLED {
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
                e.set_collect_coins(false);
            }
            let timer = e.get_var("timer") - 1;
            if timer <= 0 {
                e.set_var("state", global::WALK);
                e.set_var("timer", 0);
                e.set_var("drop_lock", 0);
                e.set_collect_coins(false);
            } else {
                e.set_var("timer", timer);
            }
        }
    } else {
        // Rolling: bounce off solid walls immediately, preserving kick speed, and roll off ledges.
        let speed = e.get_var("roll_speed");
        if speed <= 0 {
            speed = global::ROLL_SPEED;
        }
        if (dir < 0 && e.hit_wall_left) || (dir > 0 && e.hit_wall_right) {
            dir = -dir;
            e.set_var("dir", dir);
        }
        e.set_vx(dir * speed);
    }
}

fn on_stomp(e) {
    let state = e.get_var("state");
    if state == global::CURLED {
        e.no_bounce();
        if e.get_var("grace") > 0 {
            return;
        }
        if e.player_run && !e.player_carrying {
            e.set_var("state", global::CARRIED);
            e.set_var("timer", 0);
            e.set_var("grace", 0);
            e.set_var("drop_lock", 0);
            e.set_vx(0);
            e.set_vy(0);
            e.carry();
        } else if e.get_var("drop_lock") > 0 {
            e.set_var("drop_lock", 2);
        } else {
            let dir = kick_dir(e);
            e.set_var("state", global::ROLL);
            e.set_var("dir", dir);
            e.set_var("roll_speed", global::ROLL_SPEED);
            e.set_var("timer", 0);
            e.set_var("grace", global::KICK_GRACE);
            e.set_var("stomp_grace", global::KICK_STOMP_GRACE);
            e.set_vx(dir * global::ROLL_SPEED);
            e.set_collect_coins(true);
        }
    } else {
        if state == global::ROLL && e.get_var("stomp_grace") > 0 {
            e.no_bounce();
            return;
        }
        e.set_var("state", global::CURLED);
        e.set_var("timer", global::WAKE_FRAMES);
        e.set_var("grace", global::STOMP_GRACE);
        e.set_var("stomp_grace", 0);
        e.set_vx(0);
        e.set_collect_coins(false);
    }
}

fn on_touch(e) {
    if e.get_var("grace") > 0 {
        return;
    }
    let state = e.get_var("state");
    if state == global::CURLED {
        if e.player_run && !e.player_carrying {
            e.set_var("state", global::CARRIED);
            e.set_var("timer", 0);
            e.set_var("grace", 0);
            e.set_var("drop_lock", 0);
            e.set_vx(0);
            e.set_vy(0);
            e.carry();
        } else if e.get_var("drop_lock") > 0 {
            // Keep latched while the player is still overlapping from a gentle put-down.
            e.set_var("drop_lock", 2);
        } else {
            let dir = kick_dir(e);
            e.set_var("state", global::ROLL);
            e.set_var("dir", dir);
            e.set_var("roll_speed", global::ROLL_SPEED);
            e.set_var("timer", 0);
            e.set_var("grace", global::KICK_GRACE);
            e.set_vx(dir * global::ROLL_SPEED);
            e.set_collect_coins(true);
        }
    } else {
        e.hurt_player();
    }
}

fn on_release(e) {
    if e.player_down {
        e.set_var("state", global::CURLED);
        e.set_var("timer", global::WAKE_FRAMES);
        e.set_var("grace", 0);
        e.set_var("drop_lock", global::DROP_LOCK);
        e.set_vx(e.player_vx);
        e.set_vy(0);
        e.set_collect_coins(true);
    } else if e.player_up {
        e.set_var("state", global::CURLED);
        e.set_var("timer", global::WAKE_FRAMES);
        e.set_var("grace", global::TOSS_GRACE);
        e.set_var("drop_lock", 0);
        e.set_vx(e.player_vx / 2);
        e.set_vy(-global::TOSS_VY);
        e.set_collect_coins(true);
    } else {
        let dir = if e.player_facing < 0 { -1 } else { 1 };
        let boost = (dir * e.player_vx) / 2;
        let speed = global::ROLL_SPEED + if boost > 0 { boost } else { 0 };
        e.set_var("state", global::ROLL);
        e.set_var("dir", dir);
        e.set_var("roll_speed", speed);
        e.set_var("timer", 0);
        e.set_var("grace", global::KICK_GRACE);
        e.set_var("drop_lock", 0);
        e.set_vx(dir * speed);
        e.set_vy(0);
        e.set_collect_coins(true);
    }
}

fn on_collide(e, other) {
    if !other.harmful {
        return;
    }
    let state = e.get_var("state");
    if state == global::CARRIED {
        e.remove_other();
        e.remove();
    } else if state == global::ROLL || (state == global::CURLED && (e.vx != 0 || e.vy != 0 || !e.on_ground)) {
        e.remove_other();
    }
}
