Scriptname StromaLabThings extends Quest
{For tools/live/savelab.py: a mod's script that remembers a number. One more each time somebody asks.}

int Asked = 100

int Function Ask()
	Asked += 1
	return Asked
EndFunction
