#!/usr/bin/env node
import { readFileSync } from 'node:fs';
import { parseArgs } from 'node:util';
import { addAccount, listAccounts, removeAccount } from './accounts.js';
import { configPath } from './config.js';
import { detectInMessage, parseMessage } from './detect/message.js';
import { describeError, log } from './log.js';
import { promptHidden } from './prompt.js';
import { keyringStore } from './secrets.js';

const USAGE = `Blink : copie les codes de vérification reçus par mail.

Utilisation :
  blink add <email>          Ajoute un compte Gmail (mot de passe d'application)
  blink list                 Liste les comptes
  blink remove <email>       Supprime le compte et son secret
  blink start                Surveille tous les comptes
  blink test <fichier.eml>   Affiche le code détecté dans un mail enregistré

Configuration : ${configPath()}`;

async function main(argv: string[]): Promise<number> {
  const { positionals, values } = parseArgs({
    args: argv,
    allowPositionals: true,
    options: { help: { type: 'boolean', short: 'h' } },
  });
  const [command, ...args] = positionals;

  if (values.help || !command || command === 'help') {
    process.stdout.write(`${USAGE}\n`);
    return command || values.help ? 0 : 1;
  }

  switch (command) {
    case 'add':
      return cmdAdd(requireArg(args, 'blink add <email>'));
    case 'list':
      return cmdList();
    case 'remove':
      return cmdRemove(requireArg(args, 'blink remove <email>'));
    case 'start':
      return cmdStart();
    case 'test':
      return cmdTest(requireArg(args, 'blink test <fichier.eml>'));
    default:
      process.stderr.write(`Commande inconnue : ${command}\n\n${USAGE}\n`);
      return 1;
  }
}

async function cmdAdd(email: string): Promise<number> {
  const password = await promptHidden(`Mot de passe d'application pour ${email} : `);
  process.stderr.write('Test de la connexion…\n');
  try {
    const result = await addAccount(email, password, { secrets: keyringStore, verify: verifyAccount });
    process.stdout.write(
      result === 'added' ? `Compte ajouté : ${email}\n` : `Mot de passe mis à jour pour ${email}\n`,
    );
    return 0;
  } catch (error) {
    process.stderr.write(`Compte non enregistré : ${userMessage(error)}\n`);
    return 1;
  }
}

function cmdList(): number {
  const accounts = listAccounts({ secrets: keyringStore });
  if (accounts.length === 0) {
    process.stdout.write('Aucun compte. Ajoute-en un avec : blink add <email>\n');
    return 0;
  }
  for (const { email, hasSecret } of accounts) {
    process.stdout.write(hasSecret ? `${email}\n` : `${email}  (mot de passe absent du trousseau : relance blink add)\n`);
  }
  return 0;
}

function cmdRemove(email: string): number {
  const { removedFromConfig, removedSecret } = removeAccount(email, { secrets: keyringStore });
  if (!removedFromConfig && !removedSecret) {
    process.stderr.write(`Aucun compte ${email}.\n`);
    return 1;
  }
  process.stdout.write(`Compte supprimé : ${email}\n`);
  return 0;
}

async function cmdStart(): Promise<number> {
  process.stderr.write('La surveillance arrive à l’étape 3.\n');
  return 1;
}

async function cmdTest(file: string): Promise<number> {
  const message = await parseMessage(readFileSync(file));
  const result = detectInMessage(message);
  if (!result) {
    process.stdout.write('Aucun code détecté.\n');
    return 2;
  }
  process.stdout.write(`Code détecté : ${result.code} (confiance ${result.score}/100)\n`);
  return 0;
}

async function verifyAccount(_email: string, _password: string): Promise<void> {
  // Remplacé à l'étape 3 par un vrai test de connexion IMAP.
}

function requireArg(args: string[], usage: string): string {
  const value = args[0];
  if (!value) throw new UsageError(`Argument manquant. Utilisation : ${usage}`);
  return value;
}

class UsageError extends Error {}

function userMessage(error: unknown): string {
  if (error instanceof Error && (error.name === 'ConfigError' || error instanceof UsageError)) return error.message;
  if (error instanceof Error && error.message === 'Mot de passe vide.') return error.message;
  return describeError(error);
}

main(process.argv.slice(2)).then(
  (code) => {
    process.exitCode = code;
  },
  (error: unknown) => {
    log.error(userMessage(error));
    process.exitCode = 1;
  },
);
