import AVFoundation
import ExpoModulesCore
import UIKit

public final class CallProximityModule: Module {
  private var routeObserver: NSObjectProtocol?
  private var ownsMonitoring = false

  private func refresh() {
    let device = UIDevice.current
    let receiver = AVAudioSession.sharedInstance().currentRoute.outputs.contains {
      $0.portType == .builtInReceiver
    }
    if receiver && !device.isProximityMonitoringEnabled {
      device.isProximityMonitoringEnabled = true
      ownsMonitoring = device.isProximityMonitoringEnabled
    } else if !receiver && ownsMonitoring {
      device.isProximityMonitoringEnabled = false
      ownsMonitoring = false
    }
  }

  private func stop() {
    if let observer = routeObserver {
      NotificationCenter.default.removeObserver(observer)
      routeObserver = nil
    }
    if ownsMonitoring {
      UIDevice.current.isProximityMonitoringEnabled = false
      ownsMonitoring = false
    }
  }

  public func definition() -> ModuleDefinition {
    Name("OrbisCallProximity")

    AsyncFunction("monitor") { (connected: Bool, _: Bool) in
      guard connected else {
        self.stop()
        return
      }
      if self.routeObserver == nil {
        self.routeObserver = NotificationCenter.default.addObserver(
          forName: AVAudioSession.routeChangeNotification, object: nil, queue: .main
        ) { [weak self] _ in
          guard let self, self.routeObserver != nil else { return }
          self.refresh()
        }
      }
      self.refresh()
    }.runOnQueue(.main)

    OnDestroy {
      DispatchQueue.main.async { self.stop() }
    }
  }
}
