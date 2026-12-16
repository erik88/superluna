// Starlight Bow: woodland-celestial ranged weapon pickup with feathered ranger cap.
// Touching it equips the Starlight Bow powerup (tap Run to fire a straight-shooting Starlight
// Arrow with a 1-second cooldown, plus a 1-hit damage buffer) and consumes the pickup.

fn on_touch(e) {
    e.grant_powerup("starlight_bow");
    e.emit("starlight_bow_pickup");
    e.remove();
}
