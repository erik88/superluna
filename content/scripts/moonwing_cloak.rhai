// Moonwing Cloak: shimmering starlit glider cloak pickup.
// Touching it equips the Moonwing powerup (Jump-hold slow-fall, Jump+Run+L/R progressive horizontal
// gliding with midair braking, and a 1-hit damage buffer) and consumes the pickup.

fn on_touch(e) {
    e.grant_powerup("moonwing");
    e.emit("moonwing_pickup");
    e.remove();
}
