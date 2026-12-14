export type ChartConfigItem = {
  label: string;
  color?: string;
};

export type ChartConfig = Record<string, ChartConfigItem>;

export type ChartSeries = {
  key: string;
  label: string;
  color: string;
};
