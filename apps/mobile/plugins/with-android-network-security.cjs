const fs = require("node:fs");
const path = require("node:path");
const {
  withAndroidManifest,
  withDangerousMod,
} = require("expo/config-plugins");

const NETWORK_SECURITY_XML = `<?xml version="1.0" encoding="utf-8"?>
<network-security-config>
  <base-config cleartextTrafficPermitted="false">
    <trust-anchors>
      <certificates src="system" />
    </trust-anchors>
  </base-config>
</network-security-config>
`;

const DEBUG_NETWORK_SECURITY_XML = `<?xml version="1.0" encoding="utf-8"?>
<network-security-config>
  <base-config cleartextTrafficPermitted="true">
    <trust-anchors>
      <certificates src="system" />
      <certificates src="user" />
    </trust-anchors>
  </base-config>
</network-security-config>
`;

module.exports = function withAndroidNetworkSecurity(config) {
  config = withDangerousMod(config, [
    "android",
    async (modConfig) => {
      const mainXmlDir = path.join(
        modConfig.modRequest.platformProjectRoot,
        "app",
        "src",
        "main",
        "res",
        "xml",
      );
      await fs.promises.mkdir(mainXmlDir, { recursive: true });
      await fs.promises.writeFile(
        path.join(mainXmlDir, "network_security_config.xml"),
        NETWORK_SECURITY_XML,
        "utf8",
      );

      const debugXmlDir = path.join(
        modConfig.modRequest.platformProjectRoot,
        "app",
        "src",
        "debug",
        "res",
        "xml",
      );
      await fs.promises.mkdir(debugXmlDir, { recursive: true });
      await fs.promises.writeFile(
        path.join(debugXmlDir, "network_security_config.xml"),
        DEBUG_NETWORK_SECURITY_XML,
        "utf8",
      );
      return modConfig;
    },
  ]);

  return withAndroidManifest(config, (modConfig) => {
    const application = modConfig.modResults.manifest.application?.[0];
    if (!application) {
      throw new Error(
        "Could not find the Android application manifest to configure networkSecurityConfig.",
      );
    }

    application.$["android:networkSecurityConfig"] =
      "@xml/network_security_config";
    return modConfig;
  });
};
