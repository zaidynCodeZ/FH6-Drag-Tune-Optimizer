import json

def get_accel():
    accel_sum = 0
    count = 0
    avg_accel = 0

    with open(r"/Users/joshuasayo/Desktop/Program Files/Python/Projects/ForzaDragOptimizer/Launch.jsonl", "r", encoding="utf-8") as f:
        for line in f:
            clean_line = line.strip()
            if clean_line:
                data = json.loads(clean_line)
                accel_sum += data["acceleration"]
                count += 1
        avg_accel = accel_sum / count
    return avg_accel
            