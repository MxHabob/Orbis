Pod::Spec.new do |s|
  s.name = 'OrbisCallProximity'
  s.version = '1.0.0'
  s.summary = 'Receiver proximity monitoring during an Orbis call'
  s.homepage = 'https://orbis.app'
  s.license = 'Proprietary'
  s.author = 'Orbis'
  s.platform = :ios, '16.4'
  s.source = { :path => '.' }
  s.static_framework = true
  s.dependency 'ExpoModulesCore'
  s.source_files = '*.swift'
  s.swift_version = '5.9'
end
