// Moving one-way platform that follows a per-instance path (PingPong, Loop, or Once).
// Supports linear or smooth curved paths, per-instance speeds, turnaround pauses, phase offsets,
// and optional ride-triggering via initial var `wait_for_player: 1`.
// If spawned without an explicit path, patrols horizontally +/- 3 tiles around its spawn point.

const DEFAULT_SPEED = 160; // sub-pixels per frame (0.625 px/frame)
const MODE_PING_PONG = 0;
const MODE_LOOP = 1;
const MODE_ONCE = 2;
const FALLBACK_SPAN = 12288; // 3 tiles in sub-pixels (3 * 16 * 256)

fn on_spawn(e) {
    let wait = e.get_var("wait_for_player");
    e.set_var("started", if wait != 0 { 0 } else { 1 });

    if e.has_path {
        let dist = e.path_phase;
        let dir = e.get_var("dir");
        if dir == 0 {
            dir = 1;
        }
        e.set_var("dist", dist);
        e.set_var("dir", dir);
        e.set_var("pause", 0);
    } else {
        e.set_var("home_x", e.x);
        let dir = e.get_var("dir");
        if dir == 0 {
            dir = 1;
        }
        e.set_var("dir", dir);
    }
}

fn on_tick(e) {
    if e.get_var("started") == 0 {
        if e.player_standing {
            e.set_var("started", 1);
        } else {
            e.set_vx(0);
            e.set_vy(0);
            return;
        }
    }

    if e.has_path {
        let len = e.path_len;
        if len <= 0 {
            e.set_vx(0);
            e.set_vy(0);
            return;
        }

        let pause = e.get_var("pause");
        if pause > 0 {
            e.set_var("pause", pause - 1);
            e.set_vx(0);
            e.set_vy(0);
            return;
        }

        let dir = e.get_var("dir");
        if dir == 0 {
            e.set_vx(0);
            e.set_vy(0);
            return;
        }

        let speed = if e.path_speed > 0 {
            e.path_speed
        } else {
            global::DEFAULT_SPEED
        };
        let mode = e.path_mode;
        let dist = e.get_var("dist") + dir * speed;

        if mode == global::MODE_LOOP {
            while dist >= len {
                dist -= len;
            }
            while dist < 0 {
                dist += len;
            }
        } else if mode == global::MODE_ONCE {
            if dist >= len {
                dist = len;
                dir = 0;
            } else if dist <= 0 {
                dist = 0;
                dir = 0;
            }
        } else {
            // MODE_PING_PONG
            if dist >= len {
                dist = len;
                dir = -1;
                if e.path_pause > 0 {
                    e.set_var("pause", e.path_pause);
                }
            } else if dist <= 0 {
                dist = 0;
                dir = 1;
                if e.path_pause > 0 {
                    e.set_var("pause", e.path_pause);
                }
            }
        }

        let tx = e.path_x(dist);
        let ty = e.path_y(dist);
        let vx = tx - e.x;
        let vy = ty - e.y;

        e.set_var("dist", dist);
        e.set_var("dir", dir);
        e.set_vx(vx);
        e.set_vy(vy);
    } else {
        // Fallback horizontal patrol when spawned without an explicit path.
        let home_x = e.get_var("home_x");
        let dir = e.get_var("dir");
        if dir == 0 {
            dir = 1;
        }
        let next_x = e.x + dir * global::DEFAULT_SPEED;
        if next_x <= home_x - global::FALLBACK_SPAN {
            dir = 1;
        } else if next_x >= home_x + global::FALLBACK_SPAN {
            dir = -1;
        }
        e.set_var("dir", dir);
        e.set_vx(dir * global::DEFAULT_SPEED);
        e.set_vy(0);
    }
}
