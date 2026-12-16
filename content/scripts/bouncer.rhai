// Springy bumper block (visible or hidden from start).
// Hidden bouncers ("hidden_bouncer", or "bouncer" with initial var `hidden: 1`) stay invisible
// until touched by the player, then pop into view and stay visible for the rest of the run.
// Touching from any side bounces the player cleanly away from the contacted face.

const SIDE_VX = 680;       // 2.66 px/frame horizontal knockback
const UP_VY = 1248;        // 4.88 px/frame springy top bounce (jump released, ~2 tiles)
const UP_VY_HELD = 1480;   // 5.78 px/frame high top bounce (jump held, ~6 tiles)
const DOWN_VY = 640;       // 2.50 px/frame downward rebound when bumped from below
const BOUNCE_COOLDOWN = 4; // brief cooldown to prevent immediate double-trigger
const ANIM_FRAMES = 14;    // squash-and-stretch pop duration for renderer

fn on_spawn(e) {
    let start_hidden = e.kind == "hidden_bouncer" || e.get_var("hidden") != 0;
    e.set_var("revealed", if start_hidden { 0 } else { 1 });
    e.set_var("cooldown", 0);
    e.set_var("anim", 0);
}

fn on_tick(e) {
    let cd = e.get_var("cooldown");
    if cd > 0 {
        e.set_var("cooldown", cd - 1);
    }
    let anim = e.get_var("anim");
    if anim > 0 {
        e.set_var("anim", anim - 1);
    }
}

fn on_touch(e) {
    if e.get_var("cooldown") > 0 {
        return;
    }
    e.set_var("revealed", 1);
    e.set_var("cooldown", global::BOUNCE_COOLDOWN);
    e.set_var("anim", global::ANIM_FRAMES);
    e.bounce_player(
        global::SIDE_VX,
        global::UP_VY,
        global::UP_VY_HELD,
        global::DOWN_VY,
    );
}
