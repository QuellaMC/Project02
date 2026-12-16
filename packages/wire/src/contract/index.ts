/**
 * The contract, as a client imports it: every shape that crosses the
 * socket, declared by the generated file the Rust wire types write, and
 * nothing of the daemon behind it.
 */
export type * from './generated/contract.ts';
export {
  gatewayLoopbackHostnames,
  gatewayProtocolVersion,
  maxSpeakerNameLength,
} from './contract.ts';
