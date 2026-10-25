import { expect, test } from "vitest";

import {
  PLANE_TOLERANCE,
  circleLineCrossings,
  cross,
  distance,
  distanceFromLine,
  dot,
  lineCrossing,
  onSegment,
  orientation,
  samePoint,
} from "../src/plan/Plane";

const p = (x: number, y: number) => ({ x, y });

test("distance and the products of two vectors", () => {
  expect(distance(p(0, 0), p(3, 4))).toBe(5);
  expect(dot(p(1, 2), p(3, 4))).toBe(11);
  expect(cross(p(1, 0), p(0, 1))).toBe(1);
  expect(cross(p(0, 1), p(1, 0))).toBe(-1);
});

test("distanceFromLine is the distance across the line, also beyond its ends", () => {
  const line = { origin: p(0, 0), direction: p(1, 0) };
  expect(distanceFromLine(line, p(5, 2))).toBe(2);
  expect(distanceFromLine(line, p(-5, -2))).toBe(2);
  expect(distanceFromLine(line, p(7, 0))).toBe(0);
});

test("two crossing lines meet where both are extended", () => {
  const crossing = lineCrossing([p(0, 0), p(1, 0)], [p(3, -1), p(3, 1)]);
  expect(crossing?.point.x).toBeCloseTo(3);
  expect(crossing?.point.y).toBeCloseTo(0);
  expect(crossing?.along).toBeCloseTo(3);
  expect(crossing?.alongOther).toBeCloseTo(0.5);
});

test("parallel lines cross nowhere", () => {
  expect(lineCrossing([p(0, 0), p(1, 0)], [p(0, 1), p(1, 1)])).toBeNull();
  expect(lineCrossing([p(0, 0), p(1, 0)], [p(0, 0), p(2, 0)])).toBeNull();
});

test("almost parallel lines cross only beyond the tolerance of the sine", () => {
  const within = PLANE_TOLERANCE / 2;
  const beyond = PLANE_TOLERANCE * 10;
  expect(lineCrossing([p(0, 0), p(1, 0)], [p(0, 1), p(1, 1 + within)])).toBeNull();
  expect(lineCrossing([p(0, 0), p(1, 0)], [p(0, 1), p(1, 1 + beyond)])).not.toBeNull();
});

test("a line of length zero crosses nowhere", () => {
  expect(lineCrossing([p(1, 1), p(1, 1)], [p(0, 0), p(1, 0)])).toBeNull();
});

test("a point on the line of the other is its own crossing", () => {
  const crossing = lineCrossing([p(0, 0), p(2, 0)], [p(1, 0), p(1, 5)]);
  expect(crossing?.point).toEqual(p(1, 0));
});

test("a line crosses a circle twice, in order along it, and none when it only touches", () => {
  const circle = { centre: p(0, 0), radius: 5 };
  expect(circleLineCrossings(circle, p(-10, 3), p(-9, 3))).toEqual([6, 14]);
  expect(circleLineCrossings(circle, p(-10, 5), p(-9, 5))).toEqual([]);
  expect(circleLineCrossings(circle, p(-10, 6), p(-9, 6))).toEqual([]);
  expect(circleLineCrossings(circle, p(1, 1), p(1, 1))).toEqual([]);
});

test("orientation is positive for a point left of the way from a to b", () => {
  expect(orientation(p(0, 0), p(2, 0), p(1, 1))).toBe(2);
  expect(orientation(p(0, 0), p(2, 0), p(1, -1))).toBe(-2);
  expect(orientation(p(0, 0), p(2, 0), p(5, 0))).toBe(0);
});

test("samePoint holds within the tolerance on both axes", () => {
  expect(samePoint(p(1, 1), p(1 + PLANE_TOLERANCE / 2, 1))).toBe(true);
  expect(samePoint(p(1, 1), p(1 + PLANE_TOLERANCE * 2, 1))).toBe(false);
  expect(samePoint(p(1, 1), p(1, 2))).toBe(false);
});

test("onSegment holds on the segment and its ends, not on its line beyond them", () => {
  const [a, b] = [p(0, 0), p(4, 0)];
  expect(onSegment(p(2, 0), a, b)).toBe(true);
  expect(onSegment(p(4, 0), a, b)).toBe(true);
  expect(onSegment(p(5, 0), a, b)).toBe(false);
  expect(onSegment(p(2, 0.5), a, b)).toBe(false);
});
