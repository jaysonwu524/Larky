export type Counts = {
  dm: number;
  at: number;
  checked: number;
  partial: boolean;
};
export type Trial = {
  marker: string;
  since: number;
  result: Counts | null;
  sent: boolean;
  uncertain?: boolean;
  group: boolean;
  keyword: boolean;
  external?: boolean;
};
export const letter = (i: number) => String.fromCharCode(65 + i);
export type Account = {
  scopes?: string[] | null;
  refresh_until?: number | null;
  calendar: boolean;
  name: string;
  suffix: string;
  tenant: string;
  confirmed: boolean;
  verified: boolean;
  renewable: boolean;
  trial: Trial | null;
};
export type Slots = (Account | null)[];
export type Action = {
  op: string;
  target?: number;
  index: number;
  alias?: string;
  app?: string;
  secret?: string;
  keyword?: boolean;
  group?: boolean;
  external?: boolean;
  marker?: string;
};
