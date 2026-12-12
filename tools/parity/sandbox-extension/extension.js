// A tree with checkboxes (TreeItem.checkboxState), the VS Code part the mod list copies; the groups and mods are the
// ones of the dev workspace's "Parity" profile (tools/parity/checks/modlist_bg.py).
const vscode = require('vscode');

const GROUPS = {
  Armour: [['Outfit Manager', true]],
  UI: [
    ['Quiet Notifications', false],
    ['Mouse & Window Fixes', true],
  ],
  Gameplay: [['Weapon Walk', false]],
};

exports.activate = (context) => {
  const provider = {
    getChildren: (group) => (group ? GROUPS[group].map(([name, on]) => ({ name, on })) : Object.keys(GROUPS)),
    getTreeItem: (e) => {
      if (typeof e === 'string') return new vscode.TreeItem(e, vscode.TreeItemCollapsibleState.Expanded);
      const item = new vscode.TreeItem(e.name);
      item.checkboxState = e.on ? vscode.TreeItemCheckboxState.Checked : vscode.TreeItemCheckboxState.Unchecked;
      return item;
    },
  };
  const view = vscode.window.createTreeView('stromaParity.mods', {
    treeDataProvider: provider,
    canSelectMany: true,
    manageCheckboxStateManually: true,
  });
  view.onDidChangeCheckboxState((e) =>
    e.items.forEach(([item, state]) => (item.on = state === vscode.TreeItemCheckboxState.Checked)),
  );
  context.subscriptions.push(view);

  // Three toasts, as Stroma's "Developer: Show Test Notifications" raises them (same texts, same buttons).
  context.subscriptions.push(
    vscode.commands.registerCommand('stromaParity.notify', () => {
      vscode.window.showInformationMessage('Parity info message.');
      vscode.window.showWarningMessage('Parity warning message.', "Don't Show Again");
      vscode.window.showErrorMessage('Parity error message.');
    }),
  );

  // The input box Stroma's personal-API-key sign-in shows (masked, with a prompt, staying open on focus out), as
  // GitHub's personal-access-token sign-in asks for its token (github-authentication flows.ts PatFlow).
  context.subscriptions.push(
    vscode.commands.registerCommand('stromaParity.inputBox', () =>
      vscode.window.showInputBox({
        placeHolder: 'Paste your Personal API Key',
        prompt: 'Nexus Mods Personal API Key',
        password: true,
        ignoreFocusOut: true,
      }),
    ),
  );
};
