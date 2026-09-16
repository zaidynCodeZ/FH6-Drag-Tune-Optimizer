import socket
import struct
import json
from pathlib import Path
import find_first_gear
from gear_optimizer import GearOptimizer

UDP_IP = "0.0.0.0" 
UDP_PORT = 9999 

sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
sock.bind((UDP_IP, UDP_PORT))

FORZA_FORMAT = (
    "<"
    "iI"                            # 0-1: IsRaceOn, Timestamp
    "fffffffffffffffffffffffffff"   # 2-28: Engine, Accel, Vel, AngVel, YPR, Susp, Slip, WheelRot
    "iiii"                          # 29-32: RumbleStrip (Ints)
    "ffffffffffffffffffff"          # 33-52: Puddle, Rumble, SlipAngle, CombinedSlip, SuspMeters
    "iiiii"                         # 53-57: Ordinal, Class, PI, Drivetrain, Cylinders
    "I"                             # 58: CarGroup
    "fffffffffffffffffff"           # 59-77: Smashable, Pos, Speed, Power, Torque, Temp, Boost, Fuel, Dist, Laps, Time
    "H"                             # 78: LapNumber
    "BBBBBB"                        # 79-84: RacePos, Accel, Brake, Clutch, Handbrake, Gear
    "bbb"                           # 85-87: Steer, Line, AIBrake
    "x"                             # Padding (1 byte to hit exactly 324)
)

user_input = input("Would you like to run a launch test or a power test? l/p\n")
num_gears = 0
dir = Path(__file__).parent

if user_input.lower() == "p":
    print("Tune your largest gear so you can hit your top speed, and find a long straightaway you can hit your top speed on")
    top_gear_ratio = float(input("When ready, enter your top gear ratio here:\n"))
    file_path = dir / "Powercurve.jsonl"
    with open(file_path, "w") as f:
        recording = False
        last_throttle = 0
        while True:
            data, addr = sock.recvfrom(1024) 
            if len(data) == 324:
                unpacked_data = struct.unpack(FORZA_FORMAT, data)
                num_gears = unpacked_data[84]
                telemtry = {
                    "rpm": unpacked_data[4],                  # Engine RPM
                    "speed_mph": unpacked_data[10] * 2.23694, # Forward Velocity
                    "horsepower": unpacked_data[65] / 745.7   # Engine Power
                }
                
                throttle = unpacked_data[80]
                if throttle == 0 and not recording:
                    recording = True
                    print("Recording started. Shift into your largest gear and floor it until you hit top speed")
                    num_gears = unpacked_data[84]
                
                if recording and throttle >= 255 and unpacked_data[65] > 0:
                    json.dump(telemtry, f)
                    f.write("\n")

                if recording and throttle < last_throttle and unpacked_data[65] > 0:
                    recording = False
                    f.write("\n")
                    break
                    
                last_throttle = throttle
    
else:
    first_gear_ratio = float(input("Enter your first gear ratio:\n"))
    max_accel = 0
    run_test = True
    file_path = dir / "Launch.jsonl"
    while run_test:
        with open(file_path, "w") as f:
            recording = False
            counter = 0
            last_speed = 0
            while True:
                data, addr = sock.recvfrom(1024)
                if len(data) == 324:
                    unpacked_data = struct.unpack(FORZA_FORMAT, data)

                    telemetry = {
                        "acceleration": unpacked_data[7],         # Accel Z
                        "speed_mph": unpacked_data[10] * 2.23694, # Forward Velocity
                        "slip_rear_left": unpacked_data[23],      # TireSlipRatio RL
                        "slip_rear_right": unpacked_data[24],     # TireSlipRatio RR
                    }

                    throttle = unpacked_data[80]
                    if throttle == 0 and not recording:
                        recording = True
                        print("Recording started. Floor the throttle from first gear.")

                    if recording and throttle >= 255:
                        json.dump(telemetry, f)
                        f.write("\n")
                        counter += 1
                    
                        if  counter > 90 or (last_speed >= telemetry["speed_mph"] and last_speed > 10):
                            recording = False
                            f.write("\n")
                            break

                    last_speed = telemetry["speed_mph"]
        acc = find_first_gear.get_accel()
        print(f"Average Acceleration: {acc:.2f} m/s^2")
        if acc > max_accel:
            max_accel = acc
            print("New max acceleration!")
            first_gear_ratio = float(input("Log your new first gear ratio and enter it here:\n"))
        else:
            print("Slower. Go back to where you were and try again.")

        user_input = input("Run launch test again? y/n\n")
        if user_input.lower() != "y":
            run_test = False
            print(f"Best first gear ratio: {first_gear_ratio}")


user_input = input("Do you have both gears configured? y/n\n")
if user_input.lower() == "y":
    print("Enter them here")
    first_gear_ratio = float(input("First gear ratio:\n"))
    last_gear_ratio = float(input("Last gear ratio:\n"))
    optimizer = GearOptimizer(num_gears, first_gear_ratio, top_gear_ratio)
    optimizer.optimize()
    optimizer.print()
else:
    print("Run the tests, then run this program again and input your gear ratios to get optimized gears")