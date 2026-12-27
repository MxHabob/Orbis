import AVFoundation
import ExpoModulesCore
import UIKit

public final class LivePreviewAudioModule: Module {
  private var routeObserver: NSObjectProtocol?
  private var engine: AVAudioEngine?
  private var testEngine: AVAudioEngine?
  private var configured = false

  private func output() -> [String: Any] {
    let output = AVAudioSession.sharedInstance().currentRoute.outputs.first
    let kind: String
    switch output?.portType {
    case .builtInSpeaker: kind = "speaker"
    case .builtInReceiver: kind = "earpiece"
    case nil: kind = "default"
    default: kind = "headset"
    }
    return [
      "kind": kind,
      "name": kind == "headset" ? (output?.portName ?? "") : "",
      "hasReceiver": UIDevice.current.userInterfaceIdiom == .phone
    ]
  }

  private func stopMeter() {
    guard let engine else { return }
    engine.inputNode.removeTap(onBus: 0)
    engine.stop()
    self.engine = nil
  }

  private func close() {
    testEngine?.stop()
    testEngine = nil
    stopMeter()
    if configured {
      try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
      configured = false
    }
  }

  private func startMeter() throws {
    guard engine == nil else { return }
    let engine = AVAudioEngine()
    let input = engine.inputNode
    let format = input.outputFormat(forBus: 0)
    guard format.sampleRate > 0 && format.channelCount > 0 else {
      throw NSError(domain: "LivePreview", code: 1)
    }
    // Compute the meter in memory. Never write a recording or pass samples to JS.
    var lastUpdate: AVAudioFramePosition = 0
    input.installTap(onBus: 0, bufferSize: 1024, format: format) { [weak self] buffer, time in
      guard time.sampleTime - lastUpdate >= Int64(format.sampleRate / 10),
            let channel = buffer.floatChannelData?[0] else { return }
      lastUpdate = time.sampleTime
      var peak: Float = 0
      for frame in 0..<Int(buffer.frameLength) {
        peak = max(peak, abs(channel[frame]))
      }
      self?.sendEvent("onMicLevel", ["level": Double(peak)])
    }
    self.engine = engine
    do {
      try engine.start()
    } catch {
      stopMeter()
      throw error
    }
  }

  // A short, quiet test tone played through the selected call route.
  private func testOutput() throws {
    let node = AVAudioPlayerNode()
    testEngine?.stop()
    let graph = AVAudioEngine()
    testEngine = graph
    let format = AVAudioFormat(standardFormatWithSampleRate: 44100, channels: 1)!
    let frames = AVAudioFrameCount(17640)
    let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: frames)!
    buffer.frameLength = frames
    for i in 0..<Int(frames) {
      let phase = Double(i) / 44100
      let envelope = sin(Double.pi * Double(i) / Double(frames))
      buffer.floatChannelData![0][i] = Float(0.12 * envelope * sin(2 * .pi * 660 * phase))
    }
    graph.attach(node)
    graph.connect(node, to: graph.mainMixerNode, format: format)
    if !graph.isRunning { try graph.start() }
    node.scheduleBuffer(buffer, completionCallbackType: .dataPlayedBack) { [weak self, weak graph] _ in
      DispatchQueue.main.async {
        guard let self, let graph, self.testEngine === graph else { return }
        graph.stop()
        self.testEngine = nil
      }
    }
    node.play()
  }

  public func definition() -> ModuleDefinition {
    Name("OrbisLivePreviewAudio")
    Events("onOutputChanged", "onMicLevel", "onMicInterrupted")
    OnStartObserving("onOutputChanged") {
      self.routeObserver = NotificationCenter.default.addObserver(
        forName: AVAudioSession.routeChangeNotification, object: nil, queue: .main
      ) { [weak self] _ in
        self?.sendEvent("onOutputChanged", [:])
      }
    }
    OnStopObserving("onOutputChanged") {
      if let observer = self.routeObserver {
        NotificationCenter.default.removeObserver(observer)
        self.routeObserver = nil
      }
    }
    AsyncFunction("output") { self.output() }.runOnQueue(.main)
    AsyncFunction("prepare") { (speaker: Bool) in
      let session = AVAudioSession.sharedInstance()
      var options: AVAudioSession.CategoryOptions = [.allowBluetooth, .allowBluetoothA2DP, .allowAirPlay]
      if speaker { options.insert(.defaultToSpeaker) }
      try session.setCategory(.playAndRecord, mode: speaker ? .videoChat : .voiceChat, options: options)
      try session.setActive(true)
      self.configured = true
    }.runOnQueue(.main)
    AsyncFunction("monitorMic") { (enabled: Bool) in
      if enabled { try self.startMeter() } else { self.stopMeter() }
    }.runOnQueue(.main)
    AsyncFunction("testOutput") { try self.testOutput() }.runOnQueue(.main)
    AsyncFunction("close") { self.close() }.runOnQueue(.main)
    OnAppEntersBackground { self.close() }
    OnDestroy {
      if let observer = self.routeObserver { NotificationCenter.default.removeObserver(observer) }
      DispatchQueue.main.async { self.close() }
    }
  }
}
