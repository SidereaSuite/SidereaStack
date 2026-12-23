import Foundation

/// Splits a loop over rows (or any independent indices) across the CPU cores. Built on libdispatch, which exists on
/// Apple platforms, Linux and Windows, so the pixel math stays portable.
public enum ParallelRows {
    /// Calls `body` with disjoint, consecutive ranges that together cover `0..<count`, concurrently when there is
    /// more than one core and more than one index. `body` must only write to memory that belongs to its own range
    /// and must not rely on the order of the calls. Returns when every range is done.
    ///
    /// Several chunks per core even out rows of unequal cost (a Lanczos row with many NaN pixels is cheaper).
    public static func perform(count: Int, _ body: (Range<Int>) -> Void) {
        guard count > 0 else { return }
        let chunks = min(count, ProcessInfo.processInfo.activeProcessorCount * 4)
        guard chunks > 1 else {
            body(0..<count)
            return
        }
        // `concurrentPerform` waits for every iteration, so `body` and what it captures outlive the calls; the
        // contract above (disjoint writes) is what makes the sharing safe, not something the compiler can see.
        withoutActuallyEscaping(body) { body in
            let shared = UncheckedSendable(value: body)
            DispatchQueue.concurrentPerform(iterations: chunks) { chunk in
                shared.value(count * chunk / chunks ..< count * (chunk + 1) / chunks)
            }
        }
    }

    private struct UncheckedSendable<Value>: @unchecked Sendable {
        let value: Value
    }
}
