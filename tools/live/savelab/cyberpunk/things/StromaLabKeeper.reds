// The script of the made-up mod "Stroma Lab Things" (savelab.py): a number that a save keeps.
public class StromaLabKeeper extends ScriptableSystem {
  private persistent let number: Int32;

  public func Next() -> Int32 {
    this.number += 1;
    return this.number;
  }
}
