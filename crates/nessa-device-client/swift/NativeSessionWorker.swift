import Foundation

/// Dispatch adapter for the synchronous generated API. The lock owns admission;
/// the supplied serial queue owns physical calls and final native deallocation.
/// `check-worker.swift` covers cancellation, queued work and close/drain ordering.
public final class NativeSessionWorker: @unchecked Sendable {
    private enum State {
        case idle
        case working
        case closing(Task<CloseResult, Never>)
        case closed(CloseResult)
    }
    private struct CloseResult: Sendable {
        let observation: NativeCloseObservation
        let signalFailure: (any Error)?
    }
    private let lock = NSLock()
    private var state = State.idle
    private let session: NativeDeviceSession
    private let queue: DispatchQueue

    private init(session: NativeDeviceSession, queue: DispatchQueue) {
        self.session = session
        self.queue = queue
    }

    /// Compose a session off the caller's executor. Cancellation before this call
    /// refuses construction; once queued, await its result and close its owner.
    /// `tunnel` is the origin `server.reach` last named; status and product
    /// dials fall back on it when the direct one does not connect. `relay` is
    /// the relay `server.reach` last named (`host:port`); product dials and
    /// retained reads fall back on it when the direct one does not connect.
    /// With none, the session dials no relay. Like `tunnel`, one this build
    /// cannot read is left out rather than refused. `address` is nil for a
    /// gateway known only through its relay, as an account-introduced one.
    public static func open(
        root: String, directory: String, address: String?, tunnel: String? = nil,
        relay: String? = nil
    ) async throws -> NativeSessionWorker {
        try await open(root: root, directory: directory, address: address, tunnel: tunnel,
                       relay: relay, queue: DispatchQueue(label: "nessa.native.session"))
    }

    // Queue substitution stays inside this adapter/its verification module;
    // consuming UI cannot target physical native calls at the main queue.
    static func open(
        root: String, directory: String, address: String?, tunnel: String? = nil,
        relay: String? = nil, queue: DispatchQueue
    ) async throws -> NativeSessionWorker {
        try Task.checkCancellation()
        let workerQueue = DispatchQueue(label: "nessa.native.session.worker", target: queue)
        return try await withCheckedThrowingContinuation { continuation in
            workerQueue.async {
                do {
                    let session = try NativeDeviceSession.open(
                        root: root, directory: directory, address: address, tunnel: tunnel)
                    if let relay {
                        do {
                            try session.rememberRelay(relay: relay)
                        } catch NativeCallError.InvalidArgument {}
                    }
                    continuation.resume(returning: NativeSessionWorker(session: session, queue: workerQueue))
                } catch { continuation.resume(throwing: error) }
            }
        }
    }

    #if NESSA_JOINED_RECORD_VERIFIER
    // The Rust verifier constructor consumes the fixture host's launch pipe.
    static func openJoinedRecordVerifier() async throws -> NativeSessionWorker {
        try Task.checkCancellation()
        let queue = DispatchQueue(label: "nessa.native.session.worker")
        return try await withCheckedThrowingContinuation { continuation in
            queue.async {
                do {
                    let session = try NativeDeviceSession.openJoinedRecordVerifier()
                    continuation.resume(returning: NativeSessionWorker(session: session, queue: queue))
                } catch { continuation.resume(throwing: error) }
            }
        }
    }
    #endif

    // Internal so the verification executable can hold an actual admitted call.
    // Public methods expose neither a native handle nor mutable authority inputs.
    func perform<Value: Sendable>(
        _ operation: @escaping @Sendable (NativeDeviceSession, NativeReadStop) throws -> Value
    ) async throws -> Value {
        let stop = NativeReadStop()
        return try await withTaskCancellationHandler {
            try await withCheckedThrowingContinuation { continuation in
                lock.lock()
                switch state {
                case .working:
                    lock.unlock()
                    continuation.resume(throwing: NativeWorkerError.busy)
                case .closing, .closed:
                    lock.unlock()
                    continuation.resume(throwing: NativeWorkerError.closed)
                case .idle:
                    state = .working
                    // Enqueue under the admission lock, so close cannot overtake
                    // an admitted call while leaving it queued after the drain.
                    queue.async { [self] in
                        let result = Result {
                            if stop.isStopped() { throw CancellationError() }
                            return try operation(session, stop)
                        }
                        lock.lock()
                        if case .working = state { state = .idle }
                        lock.unlock()
                        continuation.resume(with: result)
                    }
                    lock.unlock()
                }
            }
        } onCancel: {
            // A canceled waiter still awaits physical completion. Its stop is
            // private to this admission, including cancellation before enqueue.
            stop.stop()
        }
    }

    // Capture receives only immutable results, never the session or its stop.
    // Keep bounded passive translation in this admission: close/drain and Busy
    // cover serialization and decoding as well as the underlying native call.
    // Captures must not synchronously wait for another operation on this owner.
    public func enroll(code: String) async throws -> NativeEnrollmentReceipt {
        try await enroll(code: code, capture: { $0 })
    }
    /// Capture a bounded passive value off UI before releasing admission.
    public func enroll<Value: Sendable>(
        code: String, capture: @escaping @Sendable (NativeEnrollmentReceipt) throws -> Value
    ) async throws -> Value {
        try await perform { session, _ in
            try capture(try session.enroll(code: code))
        }
    }
    /// Introduce this phone, signed in to `cloud`, to `computer`, a
    /// computer on the same account's device list that signed where it is
    /// reached. `deviceName` becomes "iPhone" when it shows nothing or is
    /// not a valid name. The receipt is Claimed; the owner approves at the Mac.
    public func introduce(
        cloud: NativeNessaCloud, computer: NativeCloudComputer, deviceName: String
    ) async throws -> NativeEnrollmentReceipt {
        try await introduce(cloud: cloud, computer: computer, deviceName: deviceName, capture: { $0 })
    }
    /// Capture a bounded passive value off UI before releasing admission.
    public func introduce<Value: Sendable>(
        cloud: NativeNessaCloud, computer: NativeCloudComputer, deviceName: String,
        capture: @escaping @Sendable (NativeEnrollmentReceipt) throws -> Value
    ) async throws -> Value {
        try await perform { session, _ in
            try capture(try session.introduce(cloud: cloud, computer: computer, deviceName: deviceName))
        }
    }
    /// The pending device key's short fingerprint, to compare with the Mac's.
    public func enrollmentShortFingerprint() async throws -> String? {
        try await perform { session, _ in
            try session.enrollmentShortFingerprint()
        }
    }
    public func retry(code: String) async throws -> NativeRetry {
        try await retry(code: code, capture: { $0 })
    }
    /// Capture a bounded passive value off UI before releasing admission.
    public func retry<Value: Sendable>(
        code: String, capture: @escaping @Sendable (NativeRetry) throws -> Value
    ) async throws -> Value {
        try await perform { session, _ in
            try capture(try session.retry(code: code))
        }
    }
    public func status() async throws -> NativeStatus {
        try await status(capture: { $0 })
    }
    public func localEnrollment() async throws -> NativeLocalEnrollment? {
        try await localEnrollment(capture: { $0 })
    }
    /// Capture locally saved public correlation off UI before releasing admission.
    public func localEnrollment<Value: Sendable>(
        capture: @escaping @Sendable (NativeLocalEnrollment?) throws -> Value
    ) async throws -> Value {
        try await perform { session, _ in
            try capture(try session.localEnrollment())
        }
    }
    /// Capture a bounded passive value off UI before releasing admission.
    public func status<Value: Sendable>(
        capture: @escaping @Sendable (NativeStatus) throws -> Value
    ) async throws -> Value {
        try await perform { session, _ in
            try capture(try session.status())
        }
    }
    public func follow(
        conversation: String, afterIncarnation: String?, afterPosition: String?
    ) async throws -> NativeFollow {
        try await follow(
            conversation: conversation, afterIncarnation: afterIncarnation,
            afterPosition: afterPosition, capture: { $0 })
    }
    /// Capture a bounded passive value off UI before releasing admission.
    public func follow<Value: Sendable>(
        conversation: String, afterIncarnation: String?, afterPosition: String?,
        capture: @escaping @Sendable (NativeFollow) throws -> Value
    ) async throws -> Value {
        try await perform { session, stop in
            try capture(
                try session.follow(
                    conversation: conversation, afterIncarnation: afterIncarnation,
                    afterPosition: afterPosition, stop: stop))
        }
    }
    public func refresh() async throws -> NativeRefresh {
        try await refresh(capture: { $0 })
    }
    /// Capture a bounded passive value off UI before releasing admission.
    public func refresh<Value: Sendable>(
        capture: @escaping @Sendable (NativeRefresh) throws -> Value
    ) async throws -> Value {
        try await perform { session, stop in
            try capture(try session.refresh(stop: stop))
        }
    }
    #if NESSA_JOINED_RECORD_APP
    public func catchUpOwnerRecord<Value: Sendable>(
        route: NativeOwnerRecordRoute, stamp: NativePhoneStamp, conversation: String,
        capture: @escaping @Sendable (NativeOwnerRecordCatchUp) throws -> Value
    ) async throws -> Value {
        try await perform { session, stop in
            try capture(try session.catchUpOwnerRecord(
                route: route, stamp: stamp, conversation: conversation, stop: stop))
        }
    }
    #endif

    public func bindSavedReceiver() async throws -> NativePhoneStamp {
        try await bindSavedReceiver(capture: { $0 })
    }
    /// Capture the bound stamp off UI before releasing admission.
    public func bindSavedReceiver<Value: Sendable>(
        capture: @escaping @Sendable (NativePhoneStamp) throws -> Value
    ) async throws -> Value {
        try await perform { session, _ in
            try capture(try session.bindSavedReceiver())
        }
    }
    public func publication() async throws -> NativePhoneStamp {
        try await publication(capture: { $0 })
    }
    /// Capture the current stamp off UI before releasing admission.
    public func publication<Value: Sendable>(
        capture: @escaping @Sendable (NativePhoneStamp) throws -> Value
    ) async throws -> Value {
        try await perform { session, _ in
            try capture(try session.publication())
        }
    }
    public func publishedTranscript(
        stamp: NativePhoneStamp, conversation: String, revision: String
    ) async throws -> NativeTranscript {
        try await publishedTranscript(
            stamp: stamp, conversation: conversation, revision: revision, capture: { $0 })
    }
    /// Capture a stamped transcript off UI before releasing admission.
    public func publishedTranscript<Value: Sendable>(
        stamp: NativePhoneStamp, conversation: String, revision: String,
        capture: @escaping @Sendable (NativeTranscript) throws -> Value
    ) async throws -> Value {
        try await perform { session, _ in
            try capture(
                try session.publishedTranscript(
                    stamp: stamp, conversation: conversation, revision: revision))
        }
    }
    public func publishedCataloguePage(
        stamp: NativePhoneStamp, after: NativeEntryKey?, maximum: UInt32
    ) async throws -> NativeCataloguePage? {
        try await publishedCataloguePage(
            stamp: stamp, after: after, maximum: maximum, capture: { $0 })
    }
    /// Capture a stamped catalogue page off UI before releasing admission.
    public func publishedCataloguePage<Value: Sendable>(
        stamp: NativePhoneStamp, after: NativeEntryKey?, maximum: UInt32,
        capture: @escaping @Sendable (NativeCataloguePage?) throws -> Value
    ) async throws -> Value {
        try await perform { session, _ in
            try capture(
                try session.publishedCataloguePage(stamp: stamp, after: after, maximum: maximum))
        }
    }
    public func cataloguePresence(
        stamp: NativePhoneStamp, conversation: String
    ) async throws -> NativeCataloguePresence {
        try await cataloguePresence(stamp: stamp, conversation: conversation, capture: { $0 })
    }
    /// Capture stored presence off UI before releasing admission.
    public func cataloguePresence<Value: Sendable>(
        stamp: NativePhoneStamp, conversation: String,
        capture: @escaping @Sendable (NativeCataloguePresence) throws -> Value
    ) async throws -> Value {
        try await perform { session, _ in
            try capture(try session.cataloguePresence(stamp: stamp, conversation: conversation))
        }
    }
    public func fetchArtifact(
        stamp: NativePhoneStamp, request: NativeArtifactRequest
    ) async throws -> NativeArtifactAdmission {
        try await fetchArtifact(stamp: stamp, request: request, capture: { $0 })
    }
    /// Capture one held-file admission off UI before releasing admission.
    /// The value keeps the initial status and any refusal recheck with the fetch.
    public func fetchArtifact<Value: Sendable>(
        stamp: NativePhoneStamp, request: NativeArtifactRequest,
        capture: @escaping @Sendable (NativeArtifactAdmission) throws -> Value
    ) async throws -> Value {
        try await perform { session, stop in
            try capture(try session.fetchArtifact(stamp: stamp, request: request, stop: stop))
        }
    }

    public func purgeReceipt(receiver: String) async throws -> NativePurge? {
        try await purgeReceipt(receiver: receiver, capture: { $0 })
    }
    /// Capture a bounded passive value off UI before releasing admission.
    public func purgeReceipt<Value: Sendable>(
        receiver: String, capture: @escaping @Sendable (NativePurge?) throws -> Value
    ) async throws -> Value {
        try await perform { session, _ in
            try capture(try session.purgeReceipt(receiver: receiver))
        }
    }

    public func prepareOwnerOriginal<Value: Sendable>(
        requestId: Data, discoveryJson: String,
        capture: @escaping @Sendable (NativeOwnerPhonePreparation) throws -> Value
    ) async throws -> Value {
        try await perform { session, _ in
            try capture(try session.prepareOwnerOriginal(requestId: requestId, discoveryJson: discoveryJson))
        }
    }
    public func restoreOwnerOriginal<Value: Sendable>(
        requestId: Data, discoveryJson: String,
        capture: @escaping @Sendable (NativeOwnerPhonePreparation) throws -> Value
    ) async throws -> Value {
        try await perform { session, _ in
            try capture(try session.restoreOwnerOriginal(requestId: requestId, discoveryJson: discoveryJson))
        }
    }
    public func recoverOwnerOriginal<Value: Sendable>(
        expected: NativeOwnerPhonePreparation,
        capture: @escaping @Sendable (NativeOwnerStatus) throws -> Value
    ) async throws -> Value {
        try await perform { session, _ in
            try capture(try session.recoverOwnerOriginal(expected: expected))
        }
    }
    public func openProduct(instance: String) async throws -> NativeProductWorker {
        try await perform { session, _ in
            NativeProductWorker(session: try session.openProduct(instance: instance))
        }
    }

    /// Fence dispatch synchronously and wake native I/O before the serial drain.
    /// Repeated observations share the actual owner result, including a historical
    /// failure alongside confirmed private-scope release.
    public func closeObserved<Value: Sendable>(
        capture: @escaping @Sendable (NativeCloseObservation, (any Error)?) throws -> Value
    ) async throws -> Value {
        let result = await beginObservedClose().value
        return try await withCheckedThrowingContinuation { continuation in
            queue.async {
                continuation.resume(with: Result { try capture(result.observation, result.signalFailure) })
            }
        }
    }
    public func close() async throws { try await beginClose().value }
    public func requestClose() { _ = beginObservedClose() }

    func beginClose() -> Task<Void, Error> {
        let observed = beginObservedClose()
        return Task.detached {
            let result = await observed.value
            if let error = result.signalFailure { throw error }
            if let failure = result.observation.failure() { throw NativeCallError.Session(failure: failure) }
            guard result.observation.released() else { throw NativeWorkerError.closed }
        }
    }
    private func beginObservedClose() -> Task<CloseResult, Never> {
        lock.lock()
        defer { lock.unlock() }
        switch state {
        case .closing(let task): return task
        case .closed(let result): return Task { result }
        case .idle, .working:
            let signalFailure: (any Error)?
            do { try session.requestClose(); signalFailure = nil }
            catch { signalFailure = error }
            let task = Task.detached { [self] in
                await withCheckedContinuation { continuation in
                    queue.async { [self] in
                        let result = CloseResult(observation: session.closeObserved(), signalFailure: signalFailure)
                        lock.lock()
                        state = .closed(result)
                        lock.unlock()
                        continuation.resume(returning: result)
                    }
                }
            }
            state = .closing(task)
            return task
        }
    }

    deinit {
        // Best-effort fallback for an abandoned owner. The queued capture keeps
        // native private state alive until its off-UI drain/deallocation finishes.
        let session = session
        try? session.requestClose()
        queue.async { try? session.close() }
    }
}
