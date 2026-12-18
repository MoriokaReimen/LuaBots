-- Your robot. `update` is called every frame (0.05 seconds) and returns
-- what the robot does next. This one drives in a circle and fires.
function update(input)
  return {
    throttle = 50,      -- forward speed, 0 to 100
    turn = 20,          -- -100 to 100, positive turns clockwise
    cannon = true,      -- fire the cannon
    machine_gun = false, -- fire the machine gun
    boost = false       -- triple speed while the boost reserve lasts
  }
end
