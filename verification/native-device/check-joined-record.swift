import Foundation

@main struct VerifyJoinedRecord {
    struct Progress: Sendable, Equatable {
        let receiver: String
        let origin: String
        let stream: String
        let downloaded: UInt64
        let applied: UInt64
        let facts: UInt64
        let generation: UInt64

        init(_ snapshot: NativeTranscript) {
            let scope = snapshot.scope()!
            receiver = scope.receiver()
            origin = scope.origin()
            stream = scope.stream()
            downloaded = snapshot.downloaded()!
            applied = snapshot.applied()!
            facts = snapshot.facts()!
            generation = snapshot.generation()!
        }

        func hasSameScope(as previous: Progress) -> Bool {
            receiver == previous.receiver && origin == previous.origin && stream == previous.stream
        }
    }

    static func main() async throws {
        precondition(CommandLine.arguments.count == 1)
        let worker = try await NativeSessionWorker.openJoinedRecordVerifier()
        do {
            let stamp = try await worker.bindSavedReceiver()
            let before = try await snapshot(worker, stamp: stamp)
            precondition(before.downloaded > 0 && before.applied == before.downloaded)
            for step: UInt64 in 1...2 {
                let downloaded = try await worker.perform { session, stop in
                    precondition(!Thread.isMainThread)
                    return try session.joinedRecordVerifierPage(stamp: stamp, stop: stop)
                }
                precondition(downloaded == before.downloaded + step)
                // The joined operation released the SQLite owner. Let the host
                // read the durable prefix before this worker reopens it.
                try send("JOINED \(downloaded)")
                let acknowledgement = readLine()
                precondition(acknowledgement == "CHECKED")
                let reopened = try await snapshot(worker, stamp: stamp)
                precondition(reopened.hasSameScope(as: before))
                precondition(reopened.downloaded == downloaded)
                precondition(reopened.generation == before.generation + step)
                precondition(reopened.applied == (step == 1 ? before.applied : downloaded))
                precondition(reopened.facts == before.facts + (step == 1 ? 0 : 1))
            }
            try await worker.close()
        } catch {
            try? await worker.close()
            throw error
        }
        try send("DONE")
    }

    static func snapshot(
        _ worker: NativeSessionWorker, stamp: NativePhoneStamp
    ) async throws -> Progress {
        try await worker.perform { session, _ in
            precondition(!Thread.isMainThread)
            return try Progress(session.joinedRecordVerifierSnapshot(stamp: stamp))
        }
    }

    static func send(_ line: String) throws {
        try FileHandle.standardOutput.write(contentsOf: Data((line + "\n").utf8))
    }
}
