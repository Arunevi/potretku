#!/usr/bin/env bash
# Menyiapkan dan menyalakan emulator di GitHub Actions, lalu menunggu sampai siap dipakai.
set -eo pipefail
sudo chmod 666 /dev/kvm
export PATH="$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$PATH"
echo "$PATH" | tr ':' '\n' | grep "$ANDROID_HOME" >> "$GITHUB_PATH"
python3 -m pip install --quiet pillow
(yes || true) | sdkmanager --install emulator "system-images;android-35;google_apis;x86_64" > /dev/null
export ANDROID_AVD_HOME="$HOME/.android/avd"
mkdir -p "$ANDROID_AVD_HOME"
echo no | avdmanager create avd -n uji -k "system-images;android-35;google_apis;x86_64" -d pixel_6
echo "disk.dataPartition.size=6G" >> "$ANDROID_AVD_HOME/uji.avd/config.ini"
nohup emulator -avd uji -no-window -no-audio -no-boot-anim -no-snapshot -no-metrics -gpu swiftshader_indirect -memory 4096 -cores 4 > emulator.log 2>&1 < /dev/null &
for i in $(seq 90); do
  [ "$(timeout 5 adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ] && { echo "menyala setelah $((i * 3)) detik"; exit 0; }
  sleep 3
done
tail -40 emulator.log
adb devices
exit 1
