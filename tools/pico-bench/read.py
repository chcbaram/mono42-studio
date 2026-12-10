# 측정 펌웨어 결과 읽기: 한 번의 "=== ... === end ===" 묶음을 출력한다. 인자 b 면 끝나고 BOOTSEL 로 보낸다.
import glob, sys, time, serial
port = sorted(glob.glob("/dev/cu.usbmodem*"))[0]
s = serial.Serial(port, 115200, timeout=1)
buf, start, t0 = "", -1, time.time()
while time.time() - t0 < 120:
    buf += s.read(4096).decode(errors="replace")
    a = buf.find("\n=== bench")
    if a >= 0 and "=== end ===" in buf[a:]:
        print(buf[a:buf.find("=== end ===", a) + 11].strip())
        break
if len(sys.argv) > 1 and sys.argv[1] == "b":
    s.write(b"b"); s.flush()
