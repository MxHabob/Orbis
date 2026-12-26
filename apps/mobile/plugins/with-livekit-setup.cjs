const {
  AndroidConfig,
  withAndroidManifest,
  withMainApplication,
} = require("expo/config-plugins");

const LIVEKIT_IMPORT = "import com.livekit.reactnative.LiveKitReactNative";
const LIVEKIT_SETUP_CALL = "LiveKitReactNative.setup(this)";
const REQUIRED_PERMISSIONS = [
  "android.permission.RECORD_AUDIO",
  "android.permission.MODIFY_AUDIO_SETTINGS",
];

module.exports = function withLivekitSetup(config) {
  config = withMainApplication(config, (modConfig) => {
    let contents = modConfig.modResults.contents;

    if (!contents.includes(LIVEKIT_IMPORT)) {
      contents = contents.replace(
        /package\s+[^\n]+\n/,
        (match) => `${match}\n${LIVEKIT_IMPORT}\n`,
      );
    }

    if (!contents.includes(LIVEKIT_SETUP_CALL)) {
      contents = contents.replace(
        /super\.onCreate\(\)/,
        `super.onCreate()\n    ${LIVEKIT_SETUP_CALL}`,
      );
    }

    modConfig.modResults.contents = contents;
    return modConfig;
  });

  return withAndroidManifest(config, (modConfig) => {
    const manifest = modConfig.modResults.manifest;
    const activity = AndroidConfig.Manifest.getMainActivityOrThrow(
      modConfig.modResults,
    );
    activity.$["android:supportsPictureInPicture"] = "true";
    if (!Array.isArray(manifest["uses-permission"])) {
      manifest["uses-permission"] = [];
    }
    const existing = new Set(
      manifest["uses-permission"].map((p) => p.$?.["android:name"]),
    );
    for (const perm of REQUIRED_PERMISSIONS) {
      if (!existing.has(perm)) {
        manifest["uses-permission"].push({ $: { "android:name": perm } });
      }
    }
    return modConfig;
  });
};
