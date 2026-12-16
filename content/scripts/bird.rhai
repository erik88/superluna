// Flying bird enemy that follows a per-instance path (PingPong, Loop, or Once).
// Supports linear or smooth curved paths, per-instance speeds, turnaround pauses, and phase offsets.
// If spawned without an explicit path, patrols horizontally +/- 3 tiles around its spawn point.

const DEFAULT_SPEED = 176; // sub-pixels per frame (~0.69 px/frame)
const MODE_PING_PONG = 0;
const MODE_LOOP = 1;
const MODE_ONCE = 2;
const FALLBACK_SPAN = 12288; // 3 tiles in sub-pixels (3 * 16 * 256)

fn on_spawn(e) {
    if e.has_path {
        let len = e.path_len;
        let dist = e.path_phase;
        let dir = e.get_var("dir");
        if dir == 0 {
            dir = 1;
        }
        e.set_var("dist", dist);
        e.set_var("dir", dir);
        e.set_var("pause", 0);

        let facing = e.get_var("facing");
        if facing == 0 {
            if len > 0 {
                let probe = dist + dir * 256;
                let px = e.path_x(probe);
                if px < e.x {
                    facing = -1;
                } else if px > e.x {
                    facing = 1;
                } else {
                    facing = -1;
                }
            } else {
                facing = -1;
            }
            e.set_var("facing", facing);
        }
    } else {
        e.set_var("home_x", e.x);
        let dir = e.get_var("dir");
        if dir == 0 {
            dir = -1;
        }
        e.set_var("dir", dir);
        e.set_var("facing", dir);
    }
}

fn on_tick(e) {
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

        if vx < 0 {
            e.set_var("facing", -1);
        } else if vx > 0 {
            e.set_var("facing", 1);
        }

        e.set_var("dist", dist);
        e.set_var("dir", dir);
        e.set_vx(vx);
        e.set_vy(vy);
    } else {
        // Fallback horizontal patrol when spawned without an explicit path.
        let home_x = e.get_var("home_x");
        let dir = e.get_var("dir");
        if dir == 0 {
            dir = -1;
        }
        let next_x = e.x + dir * global::DEFAULT_SPEED;
        if next_x <= home_x - global::FALLBACK_SPAN {
            dir = 1;
        } else if next_x >= home_x + global::FALLBACK_SPAN {
            dir = -1;
        }
        e.set_var("dir", dir);
        e.set_var("facing", dir);
        e.set_vx(dir * global::DEFAULT_SPEED);
        e.set_vy(0);
    }
}
