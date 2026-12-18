export namespace Geo {
  export interface Point {
    x: number;
  }
  export function dist(a: Point, b: Point): number {
    return Math.hypot(a.x - b.x, 0);
  }
}

export class Solver {
  private state = 0;
  step(dt: number): number {
    return dt;
  }
  static create(): Solver {
    return new Solver();
  }
  private reset(): void {}
}

export abstract class Base {
  abstract run(): void;
}

export function overloaded(x: string): string;
export function overloaded(x: number): number;
export function overloaded(x: any): any {
  return x;
}

export const advance = (x: number) => x + 1;
const helper = function () {};
type Alias = string;
enum Mode {
  A,
  B,
}
