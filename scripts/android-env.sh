# Source it to build for Android with the NDK that is installed, without `cargo-ndk`:
#
#   . scripts/android-env.sh
#   cargo build -p weft-mobile --lib --release --target aarch64-linux-android
#
# The NDK is found in ANDROID_NDK_HOME (or ANDROID_NDK_LATEST_HOME, which the GitHub runners
# set), else the newest one under ANDROID_HOME or the default place of the Android SDK. WEFT_ANDROID_API
# (default 30) is the level the code is linked for; the app runs on that level and above.

api="${WEFT_ANDROID_API:-30}"
ndk="${ANDROID_NDK_HOME:-${ANDROID_NDK_LATEST_HOME:-}}"
if [ -z "$ndk" ]; then
  sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}"
  [ -d "$sdk/ndk" ] || sdk="$HOME/Android/Sdk"
  ndk="$(ls -d "$sdk"/ndk/*/ 2>/dev/null | sort -V | tail -1)"
  ndk="${ndk%/}"
fi
if [ -z "$ndk" ] || [ ! -d "$ndk" ]; then
  echo "error: no Android NDK: set ANDROID_NDK_HOME" >&2
  return 1 2>/dev/null || exit 1
fi
case "$(uname -s)" in
  Darwin) host=darwin-x86_64 ;;
  *) host=linux-x86_64 ;;
esac
bin="$ndk/toolchains/llvm/prebuilt/$host/bin"
export CC_aarch64_linux_android="$bin/aarch64-linux-android$api-clang"
export CXX_aarch64_linux_android="$bin/aarch64-linux-android$api-clang++"
export AR_aarch64_linux_android="$bin/llvm-ar"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$bin/aarch64-linux-android$api-clang"
