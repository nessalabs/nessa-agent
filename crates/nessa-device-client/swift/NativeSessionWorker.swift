import Foundation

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

    public static func open(
        root: String, directory: String, address: String?, tunnel: String? = nil,
        relay: String? = nil, cloudSignedIn: Bool = false
    ) async throws -> NativeSessionWorker {
        try await open(root: root, directory: directory, address: address, tunnel: tunnel,
                       relay: relay, cloudSignedIn: cloudSignedIn, queue: DispatchQueue(label: "nessa.native.session"))
    }

    static func open(
        root: String, directory: String, address: String?, tunnel: String? = nil,
        relay: String? = nil, cloudSignedIn: Bool = false, queue: DispatchQueue
    ) async throws -> NativeSessionWorker {
        try Task.checkCancellation()
        let workerQueue = DispatchQueue(label: "nessa.native.session.worker", target: queue)
        return try await withCheckedThrowingContinuation { continuation in
            workerQueue.async {
                do {
                    let session = try NativeDeviceSession.open(
                        root: root, directory: directory, address: address, tunnel: tunnel, cloudSignedIn: cloudSignedIn)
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
            stop.stop()
        }
    }

    public func enroll(code: String) async throws -> NativeEnrollmentReceipt {
        try await enroll(code: code, capture: { $0 })
    }
    public func enroll<Value: Sendable>(
        code: String, capture: @escaping @Sendable (NativeEnrollmentReceipt) throws -> Value
    ) async throws -> Value {
        try await perform { session, _ in
            try capture(try session.enroll(code: code))
        }
    }
    public func introduce(
        cloud: NativeNessaCloud, computer: NativeCloudComputer, deviceName: String
    ) async throws -> NativeEnrollmentReceipt {
        try await introduce(cloud: cloud, computer: computer, deviceName: deviceName, capture: { $0 })
    }
    public func introduce<Value: Sendable>(
        cloud: NativeNessaCloud, computer: NativeCloudComputer, deviceName: String,
        capture: @escaping @Sendable (NativeEnrollmentReceipt) throws -> Value
    ) async throws -> Value {
        try await perform { session, _ in
            try capture(try session.introduce(cloud: cloud, computer: computer, deviceName: deviceName))
        }
    }
    public func enrollmentShortFingerprint() async throws -> String? {
        try await perform { session, _ in
            try session.enrollmentShortFingerprint()
        }
    }
    public func retry(code: String) async throws -> NativeRetry {
        try await retry(code: code, capture: { $0 })
    }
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
    public func localEnrollment<Value: Sendable>(
        capture: @escaping @Sendable (NativeLocalEnrollment?) throws -> Value
    ) async throws -> Value {
        try await perform { session, _ in
            try capture(try session.localEnrollment())
        }
    }
    public func status<Value: Sendable>(
        capture: @escaping @Sendable (NativeStatus) throws -> Value
    ) async throws -> Value {
        try await perform { session, _ in
            try capture(try session.status())
        }
    }
    public func follow(
        conversation: String, shown: ViewPlace?
    ) async throws -> NativeFollow {
        try await follow(
            conversation: conversation, shown: shown, capture: { $0 })
    }
    public func follow<Value: Sendable>(
        conversation: String, shown: ViewPlace?,
        capture: @escaping @Sendable (NativeFollow) throws -> Value
    ) async throws -> Value {
        try await perform { session, stop in
            try capture(
                try session.follow(
                    conversation: conversation, shown: shown, stop: stop))
        }
    }
    public func refresh() async throws -> NativeRefresh {
        try await refresh(capture: { $0 })
    }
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
        let session = session
        try? session.requestClose()
        queue.async { try? session.close() }
    }
}
