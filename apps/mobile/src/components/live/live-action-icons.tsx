import Svg, { Circle, Path } from "react-native-svg";

export function RaiseHandIcon({ color }: { color: string }) {
  return (
    <Svg
      width={24}
      height={24}
      viewBox="0 0 24 24"
      fill="none"
      stroke={color}
      strokeWidth={1.65}
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <Path d="M7 13.3V5.5a1.5 1.5 0 0 1 3 0V10V3.5a1.5 1.5 0 0 1 3 0V10V4.7a1.5 1.5 0 0 1 3 0V11V7.2a1.5 1.5 0 0 1 3 0V15a7 7 0 0 1-7 7c-3.2 0-5.2-1.5-6.8-4.4l-2.7-5a1.6 1.6 0 0 1 2.7-1.7L7 13.3Z" />
      <Path d="M7 13.3c2.3.4 3.6 1.7 3.8 3.8" />
    </Svg>
  );
}

export function FlipCameraIcon({ color }: { color: string }) {
  return (
    <Svg
      width={24}
      height={24}
      viewBox="0 0 24 24"
      fill="none"
      stroke={color}
      strokeWidth={1.8}
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <Circle cx={12} cy={12} r={3.25} />
      <Path d="M3 10a9.2 9.2 0 0 1 15.8-4L21 8m0-4v4h-4M21 14a9.2 9.2 0 0 1-15.8 4L3 16m0 4v-4h4" />
    </Svg>
  );
}

export function MinimizeCallIcon({ color }: { color: string }) {
  return (
    <Svg
      width={22}
      height={22}
      viewBox="0 0 24 24"
      fill="none"
      stroke={color}
      strokeWidth={1.9}
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <Path d="M3 3l6.5 6.5M4 9.5h5.5V4M21 21l-6.5-6.5M20 14.5h-5.5V20" />
    </Svg>
  );
}

export function VideoCameraIcon({ color }: { color: string }) {
  return (
    <Svg
      width={24}
      height={24}
      viewBox="0 0 24 24"
      fill="none"
      stroke={color}
      strokeWidth={1.8}
      strokeLinejoin="round"
    >
      <Path d="M5 5.5h8a2.5 2.5 0 0 1 2.5 2.5v8a2.5 2.5 0 0 1-2.5 2.5H5A2.5 2.5 0 0 1 2.5 16V8A2.5 2.5 0 0 1 5 5.5Z" />
      <Path d="m15.5 10 5.25-3a.5.5 0 0 1 .75.43v9.14a.5.5 0 0 1-.75.43l-5.25-3" />
    </Svg>
  );
}
