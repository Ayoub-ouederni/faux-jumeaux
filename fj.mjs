#!/usr/bin/env node
// The command line: compiles two programs, compares them, looks for a difference, and handles pacts
// on the Stellar test network. "node fj.mjs" alone prints the help.
import { parseArgs } from 'node:util';

import { accounts, accept, cancel, claim, contest, open, release, settle, show } from './cli/pacts.mjs';
import { build, compare, hunt } from './cli/programs.mjs';
import { watch } from './cli/watch.mjs';

const HELP = `
  Two programs that should do the same thing. Do they?

  On this computer
    build ADAPTER.c LIBRARY.c… -o NAME.fj     compile for the machine of the contract
          [-I folder] [-D NAME]               (the C compiler is downloaded the first time)
    compare ORIGINAL REWRITE INPUT            what the contract would rule on one input
    hunt ORIGINAL REWRITE EXAMPLE…            look for an input that separates them
          [--seconds 60] [-o find.bin]

  On the Stellar test network
    open ORIGINAL REWRITE                     lock money on "these two are the same"
          [--amount 100] [--share 50]         in the token's unit, and percent for the hunter
          [--days 1] [--author G…]            who wrote the rewrite, and must accept
          [--token C…] [--about "…"]          native XLM unless said otherwise
          [--memory 2]                        a rewrite that needs over twice the memory is different
          [--bond 20] [--contest 1]           take long claims, up to a billion steps: what a hunter
                                              puts down, and the days anybody has to prove them wrong
    accept PACT                               the author agrees to the two programs
    claim PACT INPUT                          show an input that separates them, and be paid
    show PACT                                 where a pact stands
    settle PACT [LONG-CLAIM]                  pay a winner who had to wait: for earlier claims, or
                                              until nobody can contest a long claim any more
    contest PACT LONG-CLAIM                   check a long claim here, and take half the bond if it lies
    watch [PACT…] [--minutes 60]              guard these pacts, or all of them: look for differences and
          [--example INPUT]…                  claim them, check long claims and contest the false ones
    release PACT                              nobody found anything in time: pay the author
    cancel PACT                               take the money back before the author accepts
    accounts                                  the test accounts made by this tool

  INPUT and EXAMPLE are the name of a file, or the text itself, or hex:00ff12.
  Every network command takes [--as NAME] to act as another test account, and [--contract C…].
`;

const COMMANDS = { build, compare, hunt, open, accept, claim, show, settle, contest, watch, release, cancel, accounts };
const OPTIONS = {
  output: { type: 'string', short: 'o' }, include: { type: 'string', short: 'I', multiple: true },
  define: { type: 'string', short: 'D', multiple: true }, seconds: { type: 'string' }, amount: { type: 'string' },
  share: { type: 'string' }, days: { type: 'string' }, author: { type: 'string' }, token: { type: 'string' },
  about: { type: 'string' }, memory: { type: 'string' }, bond: { type: 'string' }, contest: { type: 'string' },
  minutes: { type: 'string' }, example: { type: 'string', multiple: true }, as: { type: 'string' }, contract: { type: 'string' }, help: { type: 'boolean', short: 'h' },
};

const [name, ...rest] = process.argv.slice(2);
try {
  const { values, positionals } = parseArgs({ args: rest, options: OPTIONS, allowPositionals: true });
  if (values.help || !Object.hasOwn(COMMANDS, name ?? '')) {
    console.log(HELP);
    process.exitCode = !name || values.help || ['help', '--help', '-h'].includes(name) ? 0 : 1;
  } else {
    await COMMANDS[name](positionals, values);
  }
} catch (error) {
  console.error(`\n  ${error.reason ? `Refused by the contract. ${error.message}` : error.message}\n`);
  process.exitCode = 1;
}
