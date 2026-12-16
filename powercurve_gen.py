import json
import socket
import struct
import subprocess
from pathlib import Path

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

num_gears = 0
dir = Path(__file__).parent

print("Make sure to tune your first and last gears before running this script.")
first_gear_ratio = float(input("Enter your first gear ratio here:\n"))
last_gear_ratio = float(input("Enter your last gear ratio here:\n"))
target_speed = int(input("Enter your target finishing speed here (in MPH):\n"))
print("Tune your largest gear so you can hit your top speed, and find a long straightaway you can hit your top speed on")

file_path = dir / "Powercurve.jsonl"

with open(file_path, "w") as f:
    recording = False
    message = True
    last_throttle = 0

    while True:
        data, addr = sock.recvfrom(1024) 
        if len(data) == 324:
            unpacked_data = struct.unpack(FORZA_FORMAT, data)
            num_gears = unpacked_data[84]
            telemtry = {
                "rpm": unpacked_data[4],
                "speed_mph": unpacked_data[10] * 2.23694,
                "horsepower": unpacked_data[65] / 745.7
            }
            
            throttle = unpacked_data[80]
            if throttle == 0 and not recording:
                recording = True
                num_gears = unpacked_data[84]
            
            if recording and throttle >= 255:
                if message:
                    print("Trial started. Hold throttle until RPM is maxed, then release")
                    message = False
                json.dump(telemtry, f)
                f.write("\n")

            if recording and throttle < last_throttle:
                recording = False
                break
                
            last_throttle = throttle
        else:
            print(f"Received unexpected data: {len(data)} bytes")


print("Recording finished!")
print("Optimizing gear ratios...")
result = subprocess.run(["./gear_optimizer",
                        "--file", str(file_path),
                        "--first-gear", str(first_gear_ratio),
                        "--last-gear", str(last_gear_ratio),
                        "--num-gears", str(num_gears),
                        "--target-speed", str(target_speed),
                        "--trials", "10000",
                        "--json"], 
                        capture_output=True, text=True)
if result.returncode != 0:
    print("Error running gear_optimizer:")
    print(result.stderr)
else:
    output = json.loads(result.stdout)
    print("Optimal gear ratios:")
    for i, ratio in enumerate(output, start=1):
        print(f"Gear {i}: {ratio:.2f}")

