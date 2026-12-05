const fs = require("node:fs");
const path = require("node:path");
const {
  withDangerousMod,
  withGradleProperties,
} = require("expo/config-plugins");

const PROGUARD_MARKER =
  "# Orbis: R8 / ProGuard keep rules for release shrinking";
const PROGUARD_RULES = `
${PROGUARD_MARKER}
# Keep React Native, Hermes, JNI & TurboModules
-keep class com.facebook.react.** { *; }
-keep class com.facebook.hermes.unicode.** { *; }
-keep class com.facebook.jni.** { *; }
-keep class com.facebook.soloader.** { *; }

# Keep Expo Modules (reflection-based registry & autolinking)
-keep class expo.modules.** { *; }
-keepclassmembers class * extends expo.modules.kotlin.modules.Module { *; }
-dontwarn expo.modules.**

# Keep Reanimated 4 & Worklets
-keep class com.swmansion.reanimated.** { *; }
-keep class com.swmansion.worklets.** { *; }
-dontwarn com.swmansion.reanimated.**
-dontwarn com.swmansion.worklets.**

# Keep Gesture Handler, Screens, SVG, Keyboard Controller & WebView
-keep class com.swmansion.gesturehandler.** { *; }
-keep class com.swmansion.rnscreens.** { *; }
-keep class com.horcrux.svg.** { *; }
-keep class com.reactnativekeyboardcontroller.** { *; }
-keep class com.reactnativecommunity.webview.** { *; }

# Keep expo-sqlite + SQLCipher
-keep public class net.sqlcipher.** { *; }
-keep public class net.sqlcipher.database.** { *; }
-keep public class net.zetetic.** { *; }
-keepclassmembers class * extends android.database.sqlite.SQLiteOpenHelper { *; }
-dontwarn net.sqlcipher.**
-dontwarn net.zetetic.**

# Keep react-native-zeroconf (NSD / jmDNS LAN discovery)
-keep class com.balthazargronen.RCTZeroconf.** { *; }
-keep class javax.jmdns.** { *; }
-dontwarn com.balthazargronen.RCTZeroconf.**
-dontwarn javax.jmdns.**

# Keep all JNI native methods
-keepclassmembers class * {
    native <methods>;
}
`;

module.exports = function withAndroidReleaseOptimization(config) {
  config = withGradleProperties(config, (modConfig) => {
    const properties = modConfig.modResults;
    const setProp = (key, value) => {
      const existing = properties.find(
        (property) => property.type === "property" && property.key === key,
      );
      if (existing) {
        existing.value = value;
      } else {
        properties.push({ type: "property", key, value });
      }
    };

    // Compress native .so libraries inside the APK for the smallest possible single APK
    setProp("expo.useLegacyPackaging", "true");
    return modConfig;
  });

  config = withDangerousMod(config, [
    "android",
    async (modConfig) => {
      const proguardPath = path.join(
        modConfig.modRequest.platformProjectRoot,
        "app",
        "proguard-rules.pro",
      );
      let existing = "";
      if (fs.existsSync(proguardPath)) {
        existing = fs.readFileSync(proguardPath, "utf8");
      }
      if (!existing.includes(PROGUARD_MARKER)) {
        fs.writeFileSync(
          proguardPath,
          `${existing.trimEnd()}\n${PROGUARD_RULES}`,
          "utf8",
        );
      }
      return modConfig;
    },
  ]);

  return config;
};
