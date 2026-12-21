// Helper of app-compare.sh: what the shell cannot read exactly.
//
//   app-probe window <ownerName> <excludePidsCSV|-> <timeoutSec>
//       waits for a new on-screen window (>= 400x300, layer 0) of a process called <ownerName>
//       that is not one of the excluded pids; prints "<epoch seconds> <pid>" when it shows.
//   app-probe now
//       prints the epoch seconds (same clock as `window`).
//   app-probe stat <pid,pid,...>
//       prints "<cpu ns> <phys_footprint bytes> <peak phys_footprint bytes> <resident bytes>",
//       summed over the pids (proc_pid_rusage, RUSAGE_INFO_V4; the numbers Activity Monitor uses).
import CoreGraphics
import Darwin
import Foundation

func now() -> Double { Date().timeIntervalSince1970 }

func window(_ name: String, _ exclude: Set<Int32>, _ timeout: Double) -> Int32 {
    let deadline = now() + timeout
    while now() < deadline {
        let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
        for w in list {
            guard (w[kCGWindowOwnerName as String] as? String) == name,
                  let pid = w[kCGWindowOwnerPID as String] as? Int32, !exclude.contains(pid),
                  (w[kCGWindowLayer as String] as? Int) == 0,
                  let b = w[kCGWindowBounds as String] as? [String: Double],
                  (b["Width"] ?? 0) >= 400, (b["Height"] ?? 0) >= 300 else { continue }
            print(String(format: "%.6f %d", now(), pid))
            return 0
        }
        usleep(2000)
    }
    return 1
}

func stat(_ pids: [Int32]) {
    var tb = mach_timebase_info_data_t()
    mach_timebase_info(&tb)
    var cpu: UInt64 = 0, foot: UInt64 = 0, peak: UInt64 = 0, rss: UInt64 = 0
    for pid in pids {
        var info = rusage_info_v4()
        let rc = withUnsafeMutablePointer(to: &info) {
            $0.withMemoryRebound(to: rusage_info_t?.self, capacity: 1) {
                proc_pid_rusage(pid, RUSAGE_INFO_V4, $0)
            }
        }
        if rc != 0 { continue }
        cpu += (info.ri_user_time + info.ri_system_time) * UInt64(tb.numer) / UInt64(tb.denom)
        foot += info.ri_phys_footprint
        peak += info.ri_lifetime_max_phys_footprint
        rss += info.ri_resident_size
    }
    print(cpu, foot, peak, rss)
}

let a = CommandLine.arguments
switch a.count > 1 ? a[1] : "" {
case "window" where a.count == 5:
    let ex = Set(a[3].split(separator: ",").compactMap { Int32($0) })
    exit(window(a[2], ex, Double(a[4]) ?? 30))
case "now" where a.count == 2:
    print(String(format: "%.6f", now()))
case "stat" where a.count == 3:
    stat(a[2].split(separator: ",").compactMap { Int32($0) })
default:
    FileHandle.standardError.write(Data("usage: app-probe window NAME EXCLUDE TIMEOUT | now | stat PIDS\n".utf8))
    exit(2)
}
