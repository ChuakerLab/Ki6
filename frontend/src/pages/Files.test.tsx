import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const {
  popupContextMenu,
  deleteToTrash,
  listDir,
  openPath,
  inspectPath,
  pushToast,
  menuActionHandlers,
} = vi.hoisted(
  () => ({
    popupContextMenu: vi.fn(),
    deleteToTrash: vi.fn(),
    // 默认实现放在 hoisted 里：桥接层直接透传它的返回值，
    // 这样测试才能用 mockRejectedValueOnce 模拟「目录读不动」。
    listDir: vi.fn((_path: string) =>
      Promise.resolve([
        { path: '/tmp/a.txt', name: 'a.txt', isDir: false, size: 12, sizeText: '12 bytes', modified: 0 },
        { path: '/tmp/sub', name: 'sub', isDir: true, size: 0, sizeText: '-', modified: 0 },
      ]),
    ),
    openPath: vi.fn(),
    inspectPath: vi.fn(),
    pushToast: vi.fn(),
    menuActionHandlers: [] as Array<(payload: string) => void>,
  }),
);

vi.mock('../lib/bridge', () => ({
  EVENT: { filesChanged: 'files-changed', menuAction: 'menu-action' },
  api: {
    listDir: vi.fn((path: string) => listDir(path)),
    watchDir: vi.fn().mockResolvedValue(undefined),
    homeDir: vi.fn().mockResolvedValue('/tmp'),
    pickDirectory: vi.fn().mockResolvedValue(null),
    parentDir: vi.fn().mockResolvedValue('/tmp'),
    renamePath: vi.fn().mockResolvedValue(undefined),
    deleteToTrash,
    createFolder: vi.fn().mockResolvedValue(undefined),
    createFile: vi.fn().mockResolvedValue(undefined),
    openPath: openPath.mockResolvedValue(undefined),
    inspectPath,
    popupContextMenu,
  },
  onEvent: vi.fn((name: string, handler: (payload: unknown) => void) => {
    if (name === 'menu-action') {
      menuActionHandlers.push(handler as (payload: string) => void);
    }
    return Promise.resolve(() => {});
  }),
}));

vi.mock('../lib/store', async () => {
  const actual = await vi.importActual<typeof import('../lib/store')>('../lib/store');
  const state = {
    settings: null,
    strings: {
      'file.title': '文件管理',
      'file.column.name': '名称',
      'file.column.size': '大小',
      'file.column.modified': '修改时间',
      'file.newFile': '新建文件',
      'file.newFolder': '新建文件夹',
      'file.openFolder': '进入文件夹',
      'file.rename': '重命名',
      'file.delete': '删除',
      'file.reveal': '在 Finder 中显示',
      'file.search.placeholder': '搜索文件',
      'file.path.label': '当前路径',
      'file.path.placeholder': '输入路径，回车跳转',
      'file.path.notFound': '路径不存在：%@',
      'file.path.readFailed': '无法读取该目录：%@',
      'common.back': '返回',
      'common.empty': '暂无数据',
    },
    activeTab: 'files',
    toast: null,
    locale: 'zh-hans',
    search: '',
  };
  return {
    ...actual,
    useAppState: () => state,
    useAppStore: () => [state, () => {}],
    pushToast,
  };
});

import { Files } from './Files';

/** 触发一次原生右键菜单。 */
function rightClick(name: string): void {
  const cell = screen.getByText(name);
  const row = cell.closest('tr');
  if (!row) {
    throw new Error(`找不到 ${name} 所在行`);
  }
  fireEvent.contextMenu(row);
}

describe('Files', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    menuActionHandlers.length = 0;
    // 默认：输入的路径存在且是目录。
    inspectPath.mockResolvedValue({
      exists: true,
      isDir: true,
      resolved: '/tmp/sub',
      parent: '/tmp',
    });
  });

  it('渲染文件表头', async () => {
    render(<Files />);
    expect(await screen.findByText('名称')).toBeInTheDocument();
    expect(await screen.findByText('大小')).toBeInTheDocument();
  });

  it('表头可点击排序，且没有行内操作列', async () => {
    render(<Files />);
    await screen.findByText('a.txt');

    // 行内按钮与「操作」列已下线，动作全部走原生右键菜单。
    expect(screen.queryByText('操作')).not.toBeInTheDocument();

    // 点「大小」表头按大小排序：sub 是目录（0），a.txt 是 12 字节。
    fireEvent.click(screen.getByRole('button', { name: '大小' }));
    const names = screen.getAllByRole('row').slice(1).map((row) => row.textContent ?? '');
    expect(names[0]).toContain('sub');
  });

  it('显示新建文件夹与新建文件按钮', async () => {
    render(<Files />);
    expect(await screen.findByRole('button', { name: '新建文件夹' })).toBeInTheDocument();
    expect(await screen.findByRole('button', { name: '新建文件' })).toBeInTheDocument();
  });

  it('右键一行时弹出原生菜单并带上行数据', async () => {
    render(<Files />);
    await screen.findByText('a.txt');
    rightClick('a.txt');
    expect(popupContextMenu).toHaveBeenCalledWith('file', {
      path: '/tmp/a.txt',
      name: 'a.txt',
      isDir: false,
    });
  });

  it('收到 file:delete 事件时删除被右键的那一行', async () => {
    render(<Files />);
    await screen.findByText('a.txt');
    rightClick('a.txt');
    expect(menuActionHandlers.length).toBeGreaterThan(0);
    for (const handler of menuActionHandlers) {
      handler('file:delete');
    }
    await waitFor(() => expect(deleteToTrash).toHaveBeenCalledWith('/tmp/a.txt'));
  });

  it('收到 file:rename 事件时打开重命名弹窗', async () => {
    render(<Files />);
    await screen.findByText('a.txt');
    rightClick('a.txt');
    for (const handler of menuActionHandlers) {
      handler('file:rename');
    }
    expect(await screen.findByDisplayValue('a.txt')).toBeInTheDocument();
  });

  /// 交互契约：单击=选中，双击=主操作，右键=全部功能。
  it('单击一行只选中高亮，不进入目录', async () => {
    render(<Files />);
    const row = (await screen.findByText('sub')).closest('tr');
    if (!row) {
      throw new Error('找不到 sub 所在行');
    }
    fireEvent.click(row);
    expect(row).toHaveAttribute('data-selected', 'true');
    // 单击绝不进目录 —— 否则「选中」这个动作会直接改变当前视图。
    expect(listDir).not.toHaveBeenCalledWith('/tmp/sub');
  });

  it('双击目录进入该目录', async () => {
    render(<Files />);
    const row = (await screen.findByText('sub')).closest('tr');
    if (!row) {
      throw new Error('找不到 sub 所在行');
    }
    fireEvent.doubleClick(row);
    await waitFor(() => expect(listDir).toHaveBeenCalledWith('/tmp/sub'));
  });

  it('双击文件用系统默认程序打开', async () => {
    render(<Files />);
    const row = (await screen.findByText('a.txt')).closest('tr');
    if (!row) {
      throw new Error('找不到 a.txt 所在行');
    }
    fireEvent.doubleClick(row);
    await waitFor(() => expect(openPath).toHaveBeenCalledWith('/tmp/a.txt'));
  });

  it('右键菜单里的「进入文件夹」事件会切到该目录', async () => {
    render(<Files />);
    await screen.findByText('sub');
    rightClick('sub');
    for (const handler of menuActionHandlers) {
      handler('file:open:/tmp/sub');
    }
    await waitFor(() => expect(listDir).toHaveBeenCalledWith('/tmp/sub'));
  });

  /// 路径框：显示当前目录，可编辑，回车后切目录。
  describe('路径框', () => {
    it('默认显示当前目录', async () => {
      render(<Files />);
      const field = await screen.findByLabelText('当前路径');
      await waitFor(() => expect(field).toHaveValue('/tmp'));
    });

    it('点击一行后路径框跟随该行的完整路径', async () => {
      render(<Files />);
      const field = await screen.findByLabelText('当前路径');
      await waitFor(() => expect(field).toHaveValue('/tmp'));

      const row = (await screen.findByText('sub')).closest('tr');
      if (!row) {
        throw new Error('找不到 sub 所在行');
      }
      fireEvent.click(row);
      await waitFor(() => expect(field).toHaveValue('/tmp/sub'));
    });

    it('输入存在的目录后回车切到该目录', async () => {
      render(<Files />);
      const field = await screen.findByLabelText('当前路径');
      await waitFor(() => expect(field).toHaveValue('/tmp'));

      fireEvent.change(field, { target: { value: '/tmp/sub' } });
      fireEvent.keyDown(field, { key: 'Enter' });
      await waitFor(() => expect(listDir).toHaveBeenCalledWith('/tmp/sub'));
    });

    it('输入不存在的路径时给出提示并把输入框退回原值', async () => {
      inspectPath.mockResolvedValue({
        exists: false,
        isDir: false,
        resolved: '/nope',
        parent: null,
      });
      render(<Files />);
      const field = await screen.findByLabelText('当前路径');
      await waitFor(() => expect(field).toHaveValue('/tmp'));

      fireEvent.change(field, { target: { value: '/nope' } });
      fireEvent.keyDown(field, { key: 'Enter' });
      await waitFor(() =>
        expect(pushToast).toHaveBeenCalledWith('error', '路径不存在：/nope'),
      );
      // 输入框不能停在一个无效路径上。
      await waitFor(() => expect(field).toHaveValue('/tmp'));
    });

    it('输入存在的文件后回车跳到它所在的目录', async () => {
      inspectPath.mockResolvedValue({
        exists: true,
        isDir: false,
        resolved: '/tmp/sub/a.txt',
        parent: '/tmp/sub',
      });
      render(<Files />);
      const field = await screen.findByLabelText('当前路径');
      await waitFor(() => expect(field).toHaveValue('/tmp'));

      fireEvent.change(field, { target: { value: '/tmp/sub/a.txt' } });
      fireEvent.keyDown(field, { key: 'Enter' });
      await waitFor(() => expect(listDir).toHaveBeenCalledWith('/tmp/sub'));
    });

    it('相对路径按当前浏览的目录解析，而不是进程 cwd', async () => {
      render(<Files />);
      const field = await screen.findByLabelText('当前路径');
      await waitFor(() => expect(field).toHaveValue('/tmp'));

      fireEvent.change(field, { target: { value: 'sub' } });
      fireEvent.keyDown(field, { key: 'Enter' });
      await waitFor(() => expect(inspectPath).toHaveBeenCalledWith('sub', '/tmp'));
    });

    it('目录读不动时给出提示，而不是显示一个空列表', async () => {
      listDir.mockRejectedValueOnce(new Error('无法读取目录「/tmp/secret」'));
      render(<Files />);
      await waitFor(() =>
        expect(pushToast).toHaveBeenCalledWith('error', '无法读取该目录：/tmp'),
      );
    });
  });
});
