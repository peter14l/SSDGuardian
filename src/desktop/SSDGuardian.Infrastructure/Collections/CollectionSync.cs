using System.Collections.ObjectModel;

namespace SSDGuardian.Infrastructure.Collections;

/// <summary>
/// Synchronizes an ObservableCollection in-place against a new sequence of items
/// without calling Clear(), preserving UI containers, scroll position, and selection.
/// </summary>
public static class CollectionSync
{
    public static void SyncByKey<TItem, TSource, TKey>(
        ObservableCollection<TItem> target,
        IReadOnlyList<TSource> source,
        Func<TItem, TKey> targetKeySelector,
        Func<TSource, TKey> sourceKeySelector,
        Func<TSource, TItem> createItem,
        Action<TItem, TSource> updateItem,
        bool preserveExistingOrder = false)
        where TKey : notnull
    {
        var sourceKeys = new HashSet<TKey>(source.Count);
        foreach (var s in source)
        {
            sourceKeys.Add(sourceKeySelector(s));
        }

        // Remove items no longer present
        for (int i = target.Count - 1; i >= 0; i--)
        {
            if (!sourceKeys.Contains(targetKeySelector(target[i])))
            {
                target.RemoveAt(i);
            }
        }

        // Map remaining target items by key
        var existingByKey = new Dictionary<TKey, TItem>(target.Count);
        foreach (var item in target)
        {
            existingByKey[targetKeySelector(item)] = item;
        }

        // Insert, update in-place, and reorder only when preserveExistingOrder is false
        for (int desiredIndex = 0; desiredIndex < source.Count; desiredIndex++)
        {
            var src = source[desiredIndex];
            var key = sourceKeySelector(src);

            if (existingByKey.TryGetValue(key, out var existing))
            {
                updateItem(existing, src);
                if (!preserveExistingOrder)
                {
                    int currentIndex = target.IndexOf(existing);
                    if (currentIndex != desiredIndex && currentIndex >= 0)
                    {
                        target.Move(currentIndex, desiredIndex);
                    }
                }
            }
            else
            {
                var created = createItem(src);
                if (preserveExistingOrder)
                {
                    target.Add(created);
                }
                else
                {
                    target.Insert(desiredIndex, created);
                }
                existingByKey[key] = created;
            }
        }
    }
}
