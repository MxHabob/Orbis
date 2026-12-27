const { AndroidConfig } = require("expo/config-plugins");

module.exports = function withDirectApkUpdates(config) {
  if (process.env.ORBIS_DIRECT_APK !== "1") return config;
  return AndroidConfig.Permissions.withPermissions(config, [
    "android.permission.REQUEST_INSTALL_PACKAGES",
  ]);
};
