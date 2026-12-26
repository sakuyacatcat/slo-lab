export const read = ({ data }: MessageEvent<{ count: number }>) => data.count;
