/**
 * @module @orbis/mobile/components/ui/keyboard-aware-view
 *
 * Universal keyboard protection wrapper for React Native forms and input screens.
 * Handles:
 * - Automatic keyboard dismissal on background taps
 * - KeyboardAvoidingView with platform-calibrated offsets
 * - ScrollView tap persistence without swallowing button events
 */

import React from "react";
import {
  Keyboard,
  Platform,
  type StyleProp,
  TouchableWithoutFeedback,
  View,
  type ViewStyle,
} from "react-native";
import {
  KeyboardAvoidingView,
  KeyboardAwareScrollView,
} from "react-native-keyboard-controller";

interface KeyboardAwareViewProps {
  children: React.ReactNode;
  style?: StyleProp<ViewStyle>;
  contentContainerStyle?: StyleProp<ViewStyle>;
  keyboardVerticalOffset?: number;
  bottomOffset?: number;
  scrollable?: boolean;
}

export const KeyboardAwareView = React.memo<KeyboardAwareViewProps>(
  ({
    children,
    style,
    contentContainerStyle,
    keyboardVerticalOffset = 0,
    bottomOffset = 84,
    scrollable = true,
  }) => {
    const defaultOffset =
      Platform.OS === "ios" ? keyboardVerticalOffset || 20 : 0;

    if (!scrollable) {
      return (
        <KeyboardAvoidingView
          behavior={Platform.OS === "ios" ? "padding" : undefined}
          automaticOffset
          keyboardVerticalOffset={defaultOffset}
          className="flex-1"
          style={style}
        >
          <TouchableWithoutFeedback
            onPress={Keyboard.dismiss}
            accessible={false}
          >
            <View className="flex-1" style={contentContainerStyle}>
              {children}
            </View>
          </TouchableWithoutFeedback>
        </KeyboardAvoidingView>
      );
    }

    return (
      <KeyboardAwareScrollView
        className="flex-1"
        style={style}
        contentContainerStyle={contentContainerStyle}
        keyboardShouldPersistTaps="handled"
        keyboardDismissMode="on-drag"
        showsVerticalScrollIndicator={false}
        bottomOffset={bottomOffset}
      >
        {children}
      </KeyboardAwareScrollView>
    );
  },
);

KeyboardAwareView.displayName = "KeyboardAwareView";
