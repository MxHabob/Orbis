const { withAndroidManifest } = require("expo/config-plugins");

module.exports = function withAndroidCleartextTraffic(config) {
  return withAndroidManifest(config, (modConfig) => {
    const application = modConfig.modResults.manifest.application?.[0];
    if (!application) {
      throw new Error(
        "Could not find the Android application manifest to configure cleartext traffic.",
      );
    }

    application.$["android:usesCleartextTraffic"] = "false";
    return modConfig;
  });
};
