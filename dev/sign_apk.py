# -*- coding: utf-8 -*-
"""서명 안 된 APK 를 zipalign → apksigner 로 서명한다 (개발용).

사용: python -X utf8 sign_apk.py <keystore.properties> <서명 전 apk> <결과 apk> <build-tools 폴더>
  - 서명 키 파일은 읽기만 한다 (복사 · 이동 · 삭제하지 않음).
  - 비밀번호는 화면 · 기록에 남기지 않고 환경 변수로만 apksigner 에 넘긴다.
"""
import os
import subprocess
import sys

props, src, dst, bt = [os.path.abspath(x) for x in sys.argv[1:5]]
kv = {}
for line in open(props, encoding="utf-8"):
    if "=" in line and not line.lstrip().startswith("#"):
        k, v = line.split("=", 1)
        kv[k.strip()] = v.strip()
ks = os.path.join(os.path.dirname(props), kv["storeFile"])
aligned = dst + ".aligned"
NO_WIN = 0x08000000
subprocess.run([os.path.join(bt, "zipalign.exe"), "-f", "-p", "4", src, aligned], check=True, creationflags=NO_WIN)
env = dict(os.environ, SFM_KS_PASS=kv["storePassword"], SFM_KEY_PASS=kv.get("keyPassword", kv["storePassword"]))
subprocess.run(["cmd", "/c", os.path.join(bt, "apksigner.bat"), "sign", "--ks", ks, "--ks-key-alias", kv["keyAlias"],
                "--ks-pass", "env:SFM_KS_PASS", "--key-pass", "env:SFM_KEY_PASS", "--out", dst, aligned],
               check=True, env=env, creationflags=NO_WIN)
os.remove(aligned)
r = subprocess.run(["cmd", "/c", os.path.join(bt, "apksigner.bat"), "verify", "--print-certs", dst],
                   capture_output=True, text=True, creationflags=NO_WIN)
print("서명 확인:", "통과" if r.returncode == 0 else "실패")
print("\n".join(x for x in r.stdout.splitlines() if "SHA-256" in x))
print(dst, os.path.getsize(dst), "B")
